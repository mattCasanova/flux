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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    OnOrOff(OnOrOff),
    Whole(Whole),
    Number(Number),
    Text(Text),
    Name(Name),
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

// The one table of settings: a row in `constants.rs` is the only
// place a setting is declared. The typed row its reader names and
// its line of `USED` both come from it, so no setting is read and
// left out of the table.
macro_rules! settings {
    ($( $row:ident = [$section:ident] $key:ident: $kind:ident $body:tt; )*) => {
        $(
            pub(crate) const $row: $crate::setting::Setting<$crate::setting::$kind> =
                $crate::setting::Setting {
                    section: $section,
                    key: $key,
                    kind: $crate::setting::$kind $body,
                };
        )*

        pub const USED: &[$crate::setting::Setting] = &[
            $( $crate::setting::Setting {
                section: $row.section,
                key: $row.key,
                kind: $crate::setting::Kind::$kind($row.kind),
            }, )*
        ];
    };
}

pub(crate) use settings;
