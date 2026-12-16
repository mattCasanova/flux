//! What a `match` on Flux's own enums may and may not do.
//!
//! See `docs/architecture-rules.md`, rule 7. (Rule 6 is `actions.rs`.)

use std::collections::BTreeSet;
use std::sync::LazyLock;

use crate::arms::{self, Match};
use crate::known::{self, Found, Known, line};
use crate::scope;
use crate::source::SourceFile;

/// The name of every enum the text defines.
fn enums_in(text: &str) -> Vec<String> {
    known::places(text, "enum")
        .into_iter()
        .filter_map(|at| text.get(at + "enum ".len()..))
        .map(|rest| {
            let name = rest.split(|c: char| !crate::scan::is_word(c)).next();
            name.unwrap_or("").to_string()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

/// Every enum defined in Flux, the one a macro writes included.
static OURS: LazyLock<BTreeSet<String>> = LazyLock::new(|| {
    known::flux_files()
        .flat_map(|file| enums_in(file.squeezed.text()))
        .collect()
});

/// What one alternative of an arm's pattern is, as far as its
/// spelling says.
#[derive(Debug, PartialEq, Eq)]
enum Alternative<'a> {
    /// A variant of this one of Flux's enums: `Kind::A(x)`.
    Variant(&'a str),
    /// Anything at all, unnamed: `_`, `_rest`, `x @ _`.
    Rest,
    /// Anything at all, under this name: `other`.
    Named(&'a str),
    /// Something else: a number, a tuple, another crate's enum.
    Other,
}

/// `pattern` without what only says how it is held: `&`, `&mut`,
/// `ref`, `mut`.
fn held_off(pattern: &str) -> &str {
    let mut bare = pattern;
    loop {
        let next = bare.trim_start_matches('&').trim_start();
        let next = next.strip_prefix("mut ").unwrap_or(next);
        let next = next.strip_prefix("ref ").unwrap_or(next);
        if next == bare {
            return bare;
        }
        bare = next;
    }
}

/// Read one alternative. `ours` is Flux's enums; `this` is the type
/// of the `impl` the match is in, which `Self::` stands for.
fn read<'a>(
    alternative: &'a str,
    ours: &BTreeSet<String>,
    this: Option<&'a str>,
) -> Alternative<'a> {
    let bare = held_off(alternative);
    if let Some((_, bound)) = bare.split_once('@') {
        return match read(bound, ours, this) {
            Alternative::Named(_) => Alternative::Rest,
            other => other,
        };
    }
    let is_name = |name: &str| !name.is_empty() && name.chars().all(crate::scan::is_word);
    if is_name(bare) && bare.starts_with('_') {
        return Alternative::Rest;
    }
    if is_name(bare) && bare.starts_with(|c: char| c.is_ascii_lowercase()) {
        return Alternative::Named(bare);
    }
    let end = bare.find(['(', '{']).unwrap_or(bare.len());
    let mut names = bare.get(..end).unwrap_or("").rsplit("::");
    let (Some(variant), Some(of)) = (names.next(), names.next()) else {
        return Alternative::Other;
    };
    let of = if of == "Self" { this.unwrap_or(of) } else { of };
    let is_variant = is_name(variant) && variant.starts_with(|c: char| c.is_ascii_uppercase());
    if is_variant && ours.contains(of) {
        Alternative::Variant(of)
    } else {
        Alternative::Other
    }
}

/// The enum a match swallows new variants of: one whose arms are
/// variants of Flux's own enums and a rest, where the rest is taken
/// without being looked at: `_`, `_name`, `_ if …`, `A | _`,
/// `x @ _`, or a name the arm's body never uses.
fn swallowed_enum<'a>(
    file: &'a SourceFile,
    found: &Match,
    ours: &BTreeSet<String>,
) -> Option<&'a str> {
    let code = &file.squeezed;
    let this = scope::enclosing_impl(code, found.at);
    let (mut of, mut swallows) = (None, false);
    for arm in &found.arms {
        let (pattern, guard) = arms::guard_off(code.slice(arm.pattern.clone()));
        for alternative in arms::alternatives(pattern) {
            match read(alternative, ours, this) {
                Alternative::Variant(name) => of = Some(name),
                Alternative::Rest => swallows = true,
                Alternative::Named(name) => {
                    let body = code.slice(arm.body.clone());
                    let used = !known::places(body, name).is_empty()
                        || !known::places(guard, name).is_empty()
                        || arms::named_in_a_string(file, &arm.body, name);
                    swallows |= !used;
                }
                Alternative::Other => return None,
            }
        }
    }
    of.filter(|_| swallows)
}

/// The file's shipped matches with a catch-all over one of `ours`,
/// each at its `match`.
fn catch_alls(file: &SourceFile, ours: &BTreeSet<String>) -> Vec<Found> {
    arms::matches(&file.squeezed)
        .iter()
        .filter(|found| !file.in_tests(found.at))
        .filter_map(|found| {
            let of = swallowed_enum(file, found, ours)?;
            let what = format!("a catch-all arm in a match on `{of}`");
            Some(Found::at(file, found.at, &what))
        })
        .collect()
}

/// The catch-alls that stay, each with why a new variant belongs
/// under it.
const CATCH_ALLS: [Known; 2] = [
    line(
        "crates/flux-app/src/menu.rs",
        "match action {",
        "`title` puts `…` after the four items that open a chooser; any other action, a new one too, is shown by its plain label, and naming the forty others would say no more",
    )
    .within("title"),
    line(
        "crates/flux-app/src/app/settings.rs",
        "match action {",
        "`on_settings` names the global actions that need a pane; every other global action, a new one too, runs with the settings page in front, as it does anywhere else",
    )
    .within("on_settings"),
];

/// Rule 7. A match on one of Flux's own enums names every variant:
/// no `_ =>` arm, under which a variant added later would be
/// handled without anyone deciding how.
#[test]
fn a_match_on_our_own_enum_has_no_catch_all() {
    assert!(OURS.contains("Action"), "the enums were not found");
    assert!(OURS.len() > 20, "found only {} enums", OURS.len());
    let found: Vec<Found> = known::flux_files()
        .flat_map(|file| catch_alls(file, &OURS))
        .collect();
    let faults = known::faults(&found, &CATCH_ALLS);
    assert!(
        faults.is_empty(),
        "a catch-all arm over Flux's own enum (name the variants it stands for):\n{}",
        faults.join("\n")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ours() -> BTreeSet<String> {
        ["Kind", "Action"].map(str::to_string).into()
    }

    fn found(text: &str) -> usize {
        let file = SourceFile::of("crates/flux-x/src/a.rs", text);
        catch_alls(&file, &ours()).len()
    }

    #[test]
    fn the_enums_a_file_defines_are_found() {
        assert_eq!(
            enums_in("pub(crate)enum Kind{A,B}enum Other<T>{C(T)}fn enumerate(){}"),
            ["Kind", "Other"]
        );
    }

    #[test]
    fn an_alternative_is_read_by_its_spelling() {
        let ours = ours();
        let of = |alternative| read(alternative, &ours, None);
        assert_eq!(of("Kind::A"), Alternative::Variant("Kind"));
        assert_eq!(of("&Kind::B(x)"), Alternative::Variant("Kind"));
        assert_eq!(of("&mut Kind::B(x)"), Alternative::Variant("Kind"));
        assert_eq!(
            of("crate::keys::Action::Copy{..}"),
            Alternative::Variant("Action")
        );
        assert_eq!(of("k@Kind::A"), Alternative::Variant("Kind"));
    }

    #[test]
    fn a_rest_and_what_is_not_ours_are_read_by_their_spelling() {
        let ours = ours();
        let of = |alternative| read(alternative, &ours, None);
        assert_eq!(of("_"), Alternative::Rest);
        assert_eq!(of("_rest"), Alternative::Rest);
        assert_eq!(of("x@_"), Alternative::Rest);
        assert_eq!(of("other"), Alternative::Named("other"));
        assert_eq!(of("ref mut other"), Alternative::Named("other"));
        assert_eq!(of("Key::Named(x)"), Alternative::Other);
        assert_eq!(of("Some(Kind::A)"), Alternative::Other);
        assert_eq!(of("(Kind::A,_)"), Alternative::Other);
        assert_eq!(of("Kind::new"), Alternative::Other);
        assert_eq!(of("3"), Alternative::Other);
    }

    #[test]
    fn self_is_the_type_the_impl_is_for() {
        let ours = ours();
        assert_eq!(
            read("Self::A", &ours, Some("Kind")),
            Alternative::Variant("Kind")
        );
        // A constant of a struct is no variant of ours.
        assert_eq!(read("Self::MAX", &ours, Some("Size")), Alternative::Other);
        assert_eq!(read("Self::A", &ours, None), Alternative::Other);
        assert_eq!(
            found(
                "impl Size {\n    fn a(&self) -> u8 {\n        match *self {\n            Self::MAX => 1,\n            _ => 0,\n        }\n    }\n}\n"
            ),
            0
        );
    }

    #[test]
    fn a_rest_taken_without_a_look_is_a_catch_all_however_it_is_spelled() {
        let with = |rest: &str| {
            found(&format!(
                "fn a(k: Kind) -> u8 {{\n    match k {{\n        Kind::A => 1,\n        {rest}\n    }}\n}}\n"
            ))
        };
        assert_eq!(with("_ => 0,"), 1);
        assert_eq!(with("_rest => 0,"), 1);
        assert_eq!(with("_ if ready() => 0,\n        Kind::B => 2,"), 1);
        assert_eq!(with("Kind::B | _ => 0,"), 1);
        assert_eq!(with("x @ _ => 0,"), 1);
        assert_eq!(with("&mut _ => 0,"), 1);
        assert_eq!(with("other => 0,"), 1);
        assert_eq!(with("ref other => 0,"), 1);
        // Handed on, or said by name: someone looked.
        assert_eq!(with("other => other.size(),"), 0);
        assert_eq!(
            with("other => { log::warn!(\"no size for {}\", other); 0 }"),
            0
        );
        assert_eq!(
            with("other if other.is_small() => 0,\n        Kind::B => 2,"),
            0
        );
        assert_eq!(with("Kind::B => 2,"), 0);
    }

    #[test]
    fn a_catch_all_over_our_own_enum_is_found() {
        assert_eq!(
            found(
                "fn a(k: Kind) -> u8 {\n    match k {\n        Kind::A => 1,\n        Kind::B(_) | Kind::C => 2,\n        _ => 0,\n    }\n}\n"
            ),
            1
        );
        assert_eq!(
            found(
                "impl Kind {\n    fn a(&self) -> u8 {\n        match self {\n            Self::A => 1,\n            _ => 0,\n        }\n    }\n}\n"
            ),
            1
        );
        let file = SourceFile::of(
            "crates/flux-x/src/a.rs",
            "fn a(k: Kind) {\n    match k {\n        Kind::A => {}\n        _ => {}\n    }\n}\n",
        );
        let faults = known::faults(&catch_alls(&file, &ours()), &[]);
        assert_eq!(
            faults,
            ["crates/flux-x/src/a.rs:2: a catch-all arm in a match on `Kind`: match k {"]
        );
    }

    #[test]
    fn a_match_with_every_variant_named_is_let_be() {
        assert_eq!(
            found(
                "fn a(k: Kind) -> u8 {\n    match k {\n        Kind::A => 1,\n        Kind::B => 2,\n    }\n}\n"
            ),
            0
        );
        // The rest handed on by name is a choice someone made.
        assert_eq!(
            found(
                "fn a(k: Kind) -> u8 {\n    match k {\n        Kind::A => 1,\n        other => other.size(),\n    }\n}\n"
            ),
            0
        );
    }

    #[test]
    fn a_catch_all_over_anything_else_is_let_be() {
        // Someone else's enum, an `Option`, a tuple, a number.
        assert_eq!(
            found(
                "fn a(k: Key) {\n    match k {\n        Key::Enter => {}\n        _ => {}\n    }\n}\n"
            ),
            0
        );
        assert_eq!(
            found(
                "fn a(k: Option<Kind>) {\n    match k {\n        Some(Kind::A) => {}\n        _ => {}\n    }\n}\n"
            ),
            0
        );
        assert_eq!(
            found(
                "fn a(k: Kind, n: u8) {\n    match (k, n) {\n        (Kind::A, 1) => {}\n        _ => {}\n    }\n}\n"
            ),
            0
        );
        assert_eq!(
            found(
                "fn a(k: Kind) {\n    match k {\n        Kind::A => {}\n        Key::B => {}\n        _ => {}\n    }\n}\n"
            ),
            0
        );
        assert_eq!(
            found("fn a(n: u8) {\n    match n {\n        1 => {}\n        _ => {}\n    }\n}\n"),
            0
        );
        assert_eq!(
            found(
                "fn a(k: Kind) {\n    if let Kind::A = k {}\n    let b = matches!(k, Kind::A);\n}\n"
            ),
            0
        );
        assert_eq!(
            found(
                "#[cfg(test)]\nmod tests {\n    fn a(k: Kind) {\n        match k {\n            Kind::A => {}\n            _ => {}\n        }\n    }\n}\n"
            ),
            0
        );
    }
}
