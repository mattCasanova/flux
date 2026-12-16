//! A `match` and its arms, read from squeezed code.
//!
//! This is not a parser. It finds the word `match`, the brace that
//! opens its arms, and cuts the arms at `=>` and at the commas
//! between them by counting brackets. What it reads wrong is said
//! in `docs/architecture-rules.md` ("What the rules cannot see").

use std::ops::Range;

use crate::known;
use crate::scan::Squeezed;
use crate::source::SourceFile;

/// One arm: where its pattern (guard included) and its body are.
#[derive(Debug)]
pub(crate) struct Arm {
    pub(crate) pattern: Range<usize>,
    pub(crate) body: Range<usize>,
}

/// One `match`: where the word is, and its arms.
#[derive(Debug)]
pub(crate) struct Match {
    pub(crate) at: usize,
    pub(crate) arms: Vec<Arm>,
}

const fn opens(byte: u8) -> bool {
    matches!(byte, b'(' | b'[' | b'{')
}

const fn closes(byte: u8) -> bool {
    matches!(byte, b')' | b']' | b'}')
}

/// The first place from `from` and before `to` where `needle` is
/// outside every bracket opened after `from`.
pub(crate) fn find_top(text: &str, from: usize, to: usize, needle: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    for at in from..to.min(bytes.len()) {
        let rest = bytes.get(at..)?;
        if depth == 0 && rest.starts_with(needle.as_bytes()) {
            return Some(at);
        }
        match rest.first() {
            Some(byte) if opens(*byte) => depth += 1,
            Some(byte) if closes(*byte) => depth = depth.checked_sub(1)?,
            _ => {}
        }
    }
    None
}

/// Where the arm body that starts at `from` ends: at the comma that
/// follows it, outside every bracket and every `::<…>`, or at `to`.
fn body_end(text: &str, from: usize, to: usize) -> usize {
    let bytes = text.as_bytes();
    let (mut depth, mut angles) = (0usize, 0usize);
    for at in from..to {
        let rest = bytes.get(at..).unwrap_or(&[]);
        let before = at.checked_sub(1).and_then(|at| bytes.get(at));
        match rest.first() {
            Some(b',') if depth == 0 && angles == 0 => return at,
            Some(byte) if opens(*byte) => depth += 1,
            Some(byte) if closes(*byte) => depth = depth.saturating_sub(1),
            Some(b'<') if angles > 0 || before == Some(&b':') => angles += 1,
            Some(b'>') if angles > 0 && before != Some(&b'-') => angles -= 1,
            _ => {}
        }
    }
    to
}

/// Where the arm whose body starts at `from` ends. A body in braces
/// ends at its brace, comma or not, unless a call follows the brace
/// (`{ … }.len()`).
fn arm_end(code: &Squeezed, from: usize, to: usize) -> usize {
    let text = code.text();
    let block = (text.as_bytes().get(from) == Some(&b'{'))
        .then(|| code.closing(from))
        .flatten();
    match block {
        Some(close) if !matches!(text.as_bytes().get(close + 1), Some(b'.' | b'?')) => close + 1,
        _ => body_end(text, from, to),
    }
}

/// The arms between the braces at `open` and `close`.
fn arms(code: &Squeezed, open: usize, close: usize) -> Vec<Arm> {
    let text = code.text();
    let mut arms = Vec::new();
    let mut at = open + 1;
    while at < close {
        let start = code.past_attributes(at);
        let Some(arrow) = find_top(text, start, close, "=>") else {
            break;
        };
        let end = arm_end(code, arrow + 2, close);
        arms.push(Arm {
            pattern: start..arrow,
            body: arrow + 2..end,
        });
        at = end + usize::from(text.as_bytes().get(end) == Some(&b','));
    }
    arms
}

/// The braces of the body that opens after `from`: where it opens
/// and where it closes. `None` when a `;` comes before any `{`: what
/// is at `from` has no body.
pub(crate) fn body_after(code: &Squeezed, from: usize) -> Option<(usize, usize)> {
    let text = code.text();
    let open = find_top(text, from, text.len(), "{")?;
    if find_top(text, from, open, ";").is_some() {
        return None;
    }
    Some((open, code.closing(open)?))
}

/// Every `match` in the code, the ones inside others too.
pub(crate) fn matches(code: &Squeezed) -> Vec<Match> {
    let text = code.text();
    known::places(text, "match")
        .into_iter()
        .filter_map(|at| {
            // No body means this `match` opens no arms here (a word
            // in a macro's pattern, say).
            let (open, close) = body_after(code, at + "match".len())?;
            Some(Match {
                at,
                arms: arms(code, open, close),
            })
        })
        .collect()
}

/// The statement up to the place `at`: from the nearest `;`, `{` or
/// `}` before it.
pub(crate) fn head(text: &str, at: usize) -> &str {
    let before = text.get(..at).unwrap_or("");
    let start = before.rfind([';', '{', '}']).map_or(0, |cut| cut + 1);
    text.get(start..at).unwrap_or("")
}

/// A pattern cut in two at its guard: `Some(x) if x > 0` is
/// `Some(x)` and `x > 0`.
pub(crate) fn guard_off(pattern: &str) -> (&str, &str) {
    let depth = |at: usize| {
        let before = pattern.get(..at).unwrap_or("").bytes();
        before.fold(0i32, |depth, byte| {
            depth + i32::from(opens(byte)) - i32::from(closes(byte))
        })
    };
    let guard = known::places(pattern, "if")
        .into_iter()
        .find(|at| depth(*at) == 0);
    match guard {
        Some(at) => (
            pattern.get(..at).unwrap_or("").trim(),
            pattern.get(at + 2..).unwrap_or("").trim(),
        ),
        None => (pattern.trim(), ""),
    }
}

/// The alternatives of a pattern with its guard off: `A | B(x)` is
/// `A` and `B(x)`.
pub(crate) fn alternatives(pattern: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(bar) = find_top(pattern, from, pattern.len(), "|") {
        out.extend(pattern.get(from..bar));
        from = bar + 1;
    }
    out.extend(pattern.get(from..));
    out.into_iter()
        .map(str::trim)
        .filter(|alternative| !alternative.is_empty())
        .collect()
}

/// Whether a string in the lines the code at `within` is on names
/// `name` between braces: `"{e}"`, `"{e:#}"`. (The scanner blanks
/// strings, so this reads the lines as written.)
pub(crate) fn named_in_a_string(file: &SourceFile, within: &Range<usize>, name: &str) -> bool {
    let first = file.squeezed.line(within.start).saturating_sub(1);
    let last = file.squeezed.line(within.end.saturating_sub(1));
    let lines = file.lines.iter().take(last).skip(first);
    lines
        .flat_map(|line| line.split('{').skip(1))
        .filter_map(|after| after.strip_prefix(name))
        .any(|rest| rest.starts_with(['}', ':']))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan;

    /// Each match of `source` as its arms: (pattern, body).
    fn read(source: &str) -> Vec<Vec<(String, String)>> {
        let code = Squeezed::of(&scan::code(source));
        matches(&code)
            .iter()
            .map(|found| {
                let arms = found.arms.iter();
                arms.map(|arm| {
                    (
                        code.slice(arm.pattern.clone()).to_string(),
                        code.slice(arm.body.clone()).to_string(),
                    )
                })
                .collect()
            })
            .collect()
    }

    fn pairs(arms: &[(&str, &str)]) -> Vec<(String, String)> {
        arms.iter()
            .map(|(pattern, body)| ((*pattern).to_string(), (*body).to_string()))
            .collect()
    }

    #[test]
    fn a_match_is_cut_into_its_arms() {
        let found = read(
            "fn a(x: K) -> u8 {\n    match x {\n        K::A => 1,\n        K::B(n) if n > 2 => { n }\n        K::C { n, .. } | K::D(n) => call(n, 2),\n        _ => 0,\n    }\n}\n",
        );
        assert_eq!(
            found,
            [pairs(&[
                ("K::A", "1"),
                ("K::B(n)if n>2", "{n}"),
                ("K::C{n,..}|K::D(n)", "call(n,2)"),
                ("_", "0"),
            ])]
        );
    }

    #[test]
    fn a_match_inside_a_match_is_read_twice_over() {
        let found = read(
            "fn a() {\n    match x {\n        A => match y {\n            B => 1,\n            _ => 2,\n        },\n        C => 3,\n    }\n}\n",
        );
        assert_eq!(
            found,
            [
                pairs(&[("A", "match y{B=>1,_=>2,}"), ("C", "3")]),
                pairs(&[("B", "1"), ("_", "2")]),
            ]
        );
    }

    #[test]
    fn an_arm_body_holds_its_own_commas() {
        let found = read(
            "fn a() {\n    match x {\n        A => parse::<u8, E>(s),\n        B => S { a, b },\n        #[cfg(unix)]\n        C => { one() }.len(),\n        D => if c { 1 } else { 2 },\n        E => return f(a, b),\n    }\n}\n",
        );
        assert_eq!(
            found,
            [pairs(&[
                ("A", "parse::<u8,E>(s)"),
                ("B", "S{a,b}"),
                ("C", "{one()}.len()"),
                ("D", "if c{1}else{2}"),
                ("E", "return f(a,b)"),
            ])]
        );
    }

    #[test]
    fn what_is_matched_on_may_hold_brackets() {
        let found = read(
            "fn a() {\n    match self.find(|x| { x.ok }, [1, 2]) {\n        Some(x) => x,\n        None => 0,\n    }\n}\n",
        );
        assert_eq!(found, [pairs(&[("Some(x)", "x"), ("None", "0")])]);
    }

    #[test]
    fn the_word_alone_is_no_match() {
        assert_eq!(read("fn a() { let matched = matches!(x, A); }\n").len(), 0);
        assert_eq!(read("// match x { A => 1 }\nfn a() {}\n").len(), 0);
    }

    #[test]
    fn a_pattern_is_cut_at_its_guard_and_its_bars() {
        assert_eq!(guard_off("Some(x)if x>0"), ("Some(x)", "x>0"));
        assert_eq!(
            guard_off("other if!other.is_global()"),
            ("other", "!other.is_global()")
        );
        assert_eq!(guard_off("K::A|K::B"), ("K::A|K::B", ""));
        assert_eq!(guard_off("Err(notify)"), ("Err(notify)", ""));
        assert_eq!(guard_off("Key::Shift if held"), ("Key::Shift", "held"));
        assert_eq!(guard_off("Some(n if n)"), ("Some(n if n)", ""));
        assert_eq!(alternatives("K::A|K::B(x)"), ["K::A", "K::B(x)"]);
        assert_eq!(alternatives("|K::A|K::B"), ["K::A", "K::B"]);
        assert_eq!(alternatives("(A|B,C)"), ["(A|B,C)"]);
        assert_eq!(alternatives("_"), ["_"]);
    }
}
