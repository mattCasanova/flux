//! Which function, and which `impl`, a place in squeezed code is in.
//!
//! Found by counting braces from each `fn` and each `impl`, not by
//! parsing: a `fn` inside a macro's pattern, or one whose signature
//! holds a brace, is read wrongly.

use std::ops::Range;

use crate::arms::find_top;
use crate::known;
use crate::scan::{Squeezed, is_word};

/// The body of the item that `keyword` at `at` starts, braces
/// included, and the text between the keyword and the body. `None`
/// for one with no body (`fn a();` in a trait).
fn item<'a>(code: &'a Squeezed, at: usize, keyword: &str) -> Option<(&'a str, Range<usize>)> {
    let text = code.text();
    let from = at + keyword.len();
    let open = find_top(text, from, text.len(), "{")?;
    if find_top(text, from, open, ";").is_some() {
        return None;
    }
    let close = code.closing(open)?;
    Some((code.slice(from..open), open..close + 1))
}

/// The innermost item started by `keyword` whose body holds `at`:
/// the text between the keyword and its body.
fn innermost<'a>(code: &'a Squeezed, at: usize, keyword: &str) -> Option<&'a str> {
    known::places(code.text(), keyword)
        .into_iter()
        .filter(|start| *start < at)
        .filter_map(|start| item(code, start, keyword))
        .rfind(|(_, body)| body.contains(&at))
        .map(|(head, _)| head)
}

/// The name of the function the place `at` is in: the innermost
/// one, so a function inside a function is itself.
pub(crate) fn enclosing_fn(code: &Squeezed, at: usize) -> Option<&str> {
    let head = innermost(code, at, "fn")?.trim_start();
    head.split(|c: char| !is_word(c)).next()
}

/// The type the `impl` around the place `at` is for: `Kind` of
/// `impl Kind {`, of `impl<T> Trait for Kind<T> {`, of
/// `impl fmt::Display for crate::Kind {`.
pub(crate) fn enclosing_impl(code: &Squeezed, at: usize) -> Option<&str> {
    let head = innermost(code, at, "impl")?;
    let end = known::places(head, "where").first().copied();
    let head = head.get(..end.unwrap_or(head.len()))?;
    let after_for = known::places(head, "for").last().map(|at| at + "for".len());
    let of = head.get(after_for.unwrap_or(0)..)?.trim_start();
    // Past the `impl`'s own `<…>`, then the type's path up to its
    // own `<…>`.
    let of = match of.strip_prefix('<') {
        Some(rest) => rest.split_once('>').map_or(rest, |(_, after)| after),
        None => of,
    };
    let path = of.split('<').next().unwrap_or(of).trim();
    path.rsplit("::").next().filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan;

    fn squeezed(text: &str) -> Squeezed {
        Squeezed::of(&scan::code(text))
    }

    #[test]
    fn a_place_is_in_the_innermost_function_around_it() {
        let code = squeezed(concat!(
            "fn outer(a: [u8; 2]) -> u8 {\n    one();\n    fn inner() { two() }\n    three()\n}\n",
            "trait T { fn none(&self); }\nconst X: u8 = four();\n",
            "impl K {\n    pub(crate) const fn method<T: Into<u8>>(self, t: T) -> u8 where T: Copy { five() }\n}\n",
        ));
        let within = |word: &str| enclosing_fn(&code, code.finds(word)[0]);
        assert_eq!(within("one"), Some("outer"));
        assert_eq!(within("two"), Some("inner"));
        assert_eq!(within("three"), Some("outer"));
        assert_eq!(within("four"), None);
        assert_eq!(within("five"), Some("method"));
    }

    #[test]
    fn a_place_is_in_the_impl_of_a_type() {
        let of = |text: &str| {
            let code = squeezed(text);
            let at = code.finds("here")[0];
            enclosing_impl(&code, at).map(str::to_string)
        };
        let kind = Some("Kind".to_string());
        assert_eq!(of("impl Kind {\n    fn a() { here() }\n}\n"), kind);
        assert_eq!(
            of("impl<T> Trait<T> for Kind<T> {\n    fn a() { here() }\n}\n"),
            kind
        );
        assert_eq!(
            of("impl fmt::Display for crate::Kind {\n    fn a() { here() }\n}\n"),
            kind
        );
        assert_eq!(
            of("impl<T: Copy> Kind<T> where T: Ord {\n    fn a() { here() }\n}\n"),
            kind
        );
        assert_eq!(of("impl Other {}\nfn a() { here() }\n"), None);
    }
}
