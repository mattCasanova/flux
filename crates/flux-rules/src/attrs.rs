//! What an attribute or a `cfg` says, read from squeezed code
//! (`scan::Squeezed`): balanced brackets, split at commas, never a
//! fixed string, so the same thing written another way reads the
//! same.

use crate::scan::is_word;

/// The text between the parenthesis at `open` and the one that
/// closes it.
pub(crate) fn inside(text: &str, open: usize) -> Option<&str> {
    let mut depth = 0usize;
    for (at, byte) in text.bytes().enumerate().skip(open) {
        match byte {
            b'(' => depth += 1,
            b')' if depth == 1 => return text.get(open + 1..at),
            b')' => depth = depth.checked_sub(1)?,
            _ => {}
        }
    }
    None
}

/// `text` cut at its commas, but for those inside brackets.
pub(crate) fn args(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (at, byte) in text.bytes().enumerate() {
        match byte {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                out.extend(text.get(start..at));
                start = at + 1;
            }
            _ => {}
        }
    }
    out.extend(text.get(start..).filter(|last| !last.is_empty()));
    out
}

/// The words in `text`: names and keywords, in order.
pub(crate) fn words(text: &str) -> Vec<&str> {
    text.split(|c| !is_word(c))
        .filter(|word| !word.is_empty())
        .collect()
}

/// What follows `name(` in a call that is the whole of `text`.
fn call<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let rest = text
        .strip_prefix(name)
        .filter(|rest| rest.starts_with('('))?;
    let within = inside(rest, 0)?;
    (within.len() + 2 == rest.len()).then_some(within)
}

/// The text between an attribute's brackets: `a(b)` of `#[a(b)]`
/// and of `#![a(b)]`.
pub(crate) fn body(attribute: &str) -> Option<&str> {
    let rest = attribute
        .strip_prefix("#!")
        .or_else(|| attribute.strip_prefix('#'))?;
    rest.strip_prefix('[')?.strip_suffix(']')
}

/// Every condition code is switched by: of `cfg(…)` in an
/// attribute, of `cfg!(…)`, and the first part of `cfg_attr(…)`.
/// Each with the place it starts.
pub(crate) fn predicates(code: &str) -> Vec<(usize, &str)> {
    let mut found: Vec<(usize, &str)> = ["cfg(", "cfg!(", "cfg_attr("]
        .iter()
        .flat_map(|opener| {
            code.match_indices(opener).filter_map(move |(at, _)| {
                let before = at.checked_sub(1).and_then(|at| code.as_bytes().get(at));
                if before.is_some_and(|byte| is_word(char::from(*byte))) {
                    return None;
                }
                let within = inside(code, at + opener.len() - 1)?;
                let predicate = match *opener {
                    "cfg_attr(" => args(within).into_iter().next()?,
                    _ => within,
                };
                Some((at, predicate))
            })
        })
        .collect();
    found.sort_unstable();
    found
}

/// Why a condition may not be used, if it may not: it is always
/// true or always false, or it asks whether clippy or a debug build
/// is looking.
pub(crate) fn trick(predicate: &str) -> Option<&'static str> {
    let words = words(predicate);
    if predicate.contains("any()") {
        Some("`any()` is never true: code under it is in no build")
    } else if predicate.contains("all()") {
        Some("`all()` is always true: a condition that is none")
    } else if words.contains(&"false") || words.contains(&"true") {
        Some("`true` or `false` as a condition")
    } else if words.contains(&"clippy") {
        Some("a `clippy` condition: code the lints never see")
    } else if words.contains(&"debug_assertions") {
        Some("a `debug_assertions` condition: code that is in one kind of build only")
    } else {
        None
    }
}

/// Whether code under this condition is built only for tests:
/// `test`, or `all(…)` with a part that is.
pub(crate) fn test_only(predicate: &str) -> bool {
    predicate == "test"
        || call(predicate, "all").is_some_and(|parts| args(parts).into_iter().any(test_only))
}

/// Whether the attribute marks what it stands on as test code:
/// `#[test]`, or a `cfg` that is only true in a test build. Read
/// the same for the inner form, `#![cfg(test)]`.
pub(crate) fn is_test_mark(attribute: &str) -> bool {
    let Some(body) = body(attribute) else {
        return false;
    };
    body == "test" || call(body, "cfg").is_some_and(test_only)
}

/// Whether a module may be switched by this condition: by `test`
/// and by what the target is, and by nothing else. A module under a
/// feature or a made-up flag is a file some builds never see.
pub(crate) fn switches_a_module(predicate: &str) -> bool {
    let plain = ["all", "any", "not", "test", "unix", "windows"];
    words(predicate)
        .into_iter()
        .all(|word| plain.contains(&word) || word.starts_with("target_"))
}

/// The condition of a `#[cfg(…)]` attribute.
pub(crate) fn cfg_of(attribute: &str) -> Option<&str> {
    call(body(attribute)?, "cfg")
}

/// Whether the attribute moves a module's file: `#[path = …]`, or
/// a `cfg_attr` that applies one.
pub(crate) fn sets_path(attribute: &str) -> bool {
    fn applies(body: &str) -> bool {
        body.starts_with("path=")
            || call(body, "cfg_attr")
                .is_some_and(|parts| args(parts).into_iter().skip(1).any(applies))
    }
    body(attribute).is_some_and(applies)
}

/// The lints each `expect(…)` in the attribute names, sorted. One
/// list for each `expect`, wherever in the attribute it is.
pub(crate) fn expect_lints(attribute: &str) -> Vec<Vec<String>> {
    let opener = "expect(";
    attribute
        .match_indices(opener)
        .filter(|(at, _)| {
            let before = at
                .checked_sub(1)
                .and_then(|at| attribute.as_bytes().get(at));
            !before.is_some_and(|byte| is_word(char::from(*byte)))
        })
        .filter_map(|(at, _)| inside(attribute, at + opener.len() - 1))
        .map(|within| {
            let mut lints: Vec<String> = args(within)
                .into_iter()
                .filter(|part| !part.starts_with("reason="))
                .map(str::to_string)
                .collect();
            lints.sort_unstable();
            lints
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brackets_are_matched_and_commas_inside_them_left() {
        assert_eq!(inside("cfg(all(a,b),c)x", 3), Some("all(a,b),c"));
        assert_eq!(inside("cfg(all(a", 3), None);
        assert_eq!(args("all(a,b),c,d[1,2]"), ["all(a,b)", "c", "d[1,2]"]);
        assert_eq!(args("a,"), ["a"]);
        assert_eq!(args(""), [""; 0]);
        assert_eq!(
            words("not(all(debug_assertions,target_os=\"\"))"),
            ["not", "all", "debug_assertions", "target_os"]
        );
        assert_eq!(body("#[a(b)]"), Some("a(b)"));
        assert_eq!(body("#![a(b)]"), Some("a(b)"));
    }

    #[test]
    fn every_condition_is_found_wherever_it_is_written() {
        let code = "#[cfg(not(clippy))]fn a(){if cfg!(all(unix,x)){}}#[cfg_attr(any(),allow(y))]#![cfg(test)]";
        let found: Vec<&str> = predicates(code)
            .into_iter()
            .map(|(_, predicate)| predicate)
            .collect();
        assert_eq!(found, ["not(clippy)", "all(unix,x)", "any()", "test"]);
        assert!(predicates("my_cfg(a)").is_empty());
    }

    #[test]
    fn a_condition_that_is_a_trick_is_known() {
        for bad in [
            "any()",
            "all()",
            "not(any())",
            "false",
            "true",
            "clippy",
            "not(clippy)",
            "all(unix,not(clippy))",
            "debug_assertions",
            "not(debug_assertions)",
            "not(all(debug_assertions))",
            "any(test,debug_assertions)",
        ] {
            assert!(trick(bad).is_some(), "{bad}");
        }
        for good in [
            "test",
            "unix",
            "target_os=\"\"",
            "all(test,unix)",
            "any(target_os=\"\",test)",
            "feature=\"\"",
        ] {
            assert_eq!(trick(good), None, "{good}");
        }
    }

    #[test]
    fn test_and_something_is_test_code_but_test_or_something_is_not() {
        assert!(is_test_mark("#[test]"));
        assert!(is_test_mark("#[cfg(test)]"));
        assert!(is_test_mark("#![cfg(test)]"));
        assert!(is_test_mark("#[cfg(all(test,unix))]"));
        assert!(is_test_mark("#[cfg(all(unix,all(test,x)))]"));
        assert!(!is_test_mark("#[cfg(any(test,unix))]"));
        assert!(!is_test_mark("#[cfg(not(test))]"));
        assert!(!is_test_mark("#[cfg(all(unix,any(test,x)))]"));
        assert!(!is_test_mark("#[cfg(tests)]"));
        assert!(!is_test_mark("#[cfg_attr(test,x)]"));
        assert!(!is_test_mark("#[cfg(all(test,unix))x]"));
    }

    #[test]
    fn a_module_is_switched_by_test_or_target_only() {
        assert!(switches_a_module("test"));
        assert!(switches_a_module("unix"));
        assert!(switches_a_module("all(test,not(target_os=\"\"))"));
        assert!(switches_a_module("any(target_os=\"\",target_arch=\"\")"));
        assert!(!switches_a_module("feature=\"\""));
        assert!(!switches_a_module("all(unix,flux_extra)"));
        assert_eq!(cfg_of("#[cfg(unix)]"), Some("unix"));
        assert_eq!(cfg_of("#[cfg_attr(unix,x)]"), None);
    }

    #[test]
    fn only_the_path_attribute_moves_a_module() {
        assert!(sets_path("#[path=\"\"]"));
        assert!(sets_path("#[cfg_attr(unix,path=\"\")]"));
        assert!(sets_path("#[cfg_attr(unix,x,cfg_attr(y,path=\"\"))]"));
        assert!(sets_path("#![path=\"\"]"));
        assert!(!sets_path("#[custom(path=\"\")]"));
        assert!(!sets_path("#[cfg_attr(path=\"\",x)]"));
        assert!(!sets_path("#[xpath=\"\"]"));
    }

    #[test]
    fn the_lints_of_an_expect_are_read_sorted_without_the_reason() {
        assert_eq!(
            expect_lints("#[expect(clippy::b,clippy::a,reason=\"\")]"),
            [["clippy::a", "clippy::b"]]
        );
        assert_eq!(
            expect_lints("#[cfg_attr(unix,expect(dead_code,reason=\"\"))]"),
            [["dead_code"]]
        );
        assert_eq!(expect_lints("#![expect(a)]"), [["a"]]);
        assert!(expect_lints("#[should_panic(expected=\"\")]").is_empty());
        assert!(expect_lints("#[my_expect(a)]").is_empty());
    }
}
