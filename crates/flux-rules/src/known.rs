//! What a rule found, and the places a rule lets be by name.
//!
//! A rule that has exceptions names each one: the file, the
//! function when it matters, a few words of the line, and why. An
//! exception for a line says how many lines it is for, and fails
//! when it matches more or fewer; one for a file or a function
//! fails when it matches nothing. So the lists cannot go stale, and
//! a line cannot ride in under another's words.

use crate::scan::is_word;
use crate::scope;
use std::collections::BTreeSet;

use crate::source::{SourceFile, Tree};

/// One thing a rule found.
#[derive(Debug)]
pub(crate) struct Found {
    file: String,
    line: usize,
    /// The line of source it is on, as written.
    text: String,
    /// The function it is in, if it is in one.
    func: String,
    what: String,
}

impl Found {
    /// What was found at `at`, a place in the file's squeezed code.
    pub(crate) fn at(file: &SourceFile, at: usize, what: &str) -> Self {
        let line = file.squeezed.line(at);
        let text = line.checked_sub(1).and_then(|line| file.lines.get(line));
        Self {
            file: file.name.clone(),
            line,
            text: text.map_or("", |text| text.trim()).to_string(),
            func: scope::enclosing_fn(&file.squeezed, at)
                .unwrap_or("")
                .to_string(),
            what: what.to_string(),
        }
    }

    fn said(&self) -> String {
        format!("{}:{}: {}: {}", self.file, self.line, self.what, self.text)
    }
}

/// A place a rule lets be: `file` (or every file under it, when it
/// ends in `/`), inside the function `func` (anywhere, when empty),
/// on a line holding `quote` (any line, when empty), and why.
/// `lines` is how many lines it is for: exactly that many must
/// match (any number but none, when 0).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Known {
    pub(crate) file: &'static str,
    pub(crate) func: &'static str,
    pub(crate) quote: &'static str,
    pub(crate) lines: usize,
    pub(crate) why: &'static str,
}

/// A whole file (or folder) let be.
pub(crate) const fn file(file: &'static str, why: &'static str) -> Known {
    Known {
        file,
        func: "",
        quote: "",
        lines: 0,
        why,
    }
}

/// One function of a file let be.
pub(crate) const fn function(file: &'static str, func: &'static str, why: &'static str) -> Known {
    Known {
        file,
        func,
        quote: "",
        lines: 0,
        why,
    }
}

/// One line of a file let be: exactly one line may hold `quote`.
pub(crate) const fn line(file: &'static str, quote: &'static str, why: &'static str) -> Known {
    Known {
        file,
        func: "",
        quote,
        lines: 1,
        why,
    }
}

impl Known {
    /// The same, for exactly `lines` lines.
    pub(crate) const fn times(mut self, lines: usize) -> Self {
        self.lines = lines;
        self
    }

    /// The same, inside the function `func` only.
    pub(crate) const fn within(mut self, func: &'static str) -> Self {
        self.func = func;
        self
    }

    /// Whether this is an exception for what was found.
    pub(crate) fn covers(&self, found: &Found) -> bool {
        let here = if self.file.ends_with('/') {
            found.file.starts_with(self.file)
        } else {
            found.file == self.file
        };
        let in_func = self.func.is_empty() || found.func == self.func;
        here && in_func && found.text.contains(self.quote)
    }

    /// How many lines it covers among what was found.
    fn covered(&self, found: &[Found]) -> usize {
        let lines: BTreeSet<(&str, usize)> = found
            .iter()
            .filter(|found| self.covers(found))
            .map(|found| (found.file.as_str(), found.line))
            .collect();
        lines.len()
    }

    fn said(&self) -> String {
        let func = if self.func.is_empty() {
            String::new()
        } else {
            format!(" fn {}", self.func)
        };
        format!("{}{func} `{}`", self.file, self.quote)
    }
}

/// What is wrong: each thing found that no exception covers, each
/// exception that covers nothing or the wrong number of lines, and
/// each exception with no reason.
pub(crate) fn faults(found: &[Found], known: &[Known]) -> Vec<String> {
    let loose = found
        .iter()
        .filter(|found| !known.iter().any(|known| known.covers(found)))
        .map(Found::said);
    let idle = known.iter().filter_map(|known| {
        let covered = known.covered(found);
        let said = known.said();
        match (covered, known.lines) {
            (0, _) => Some(format!(
                "{said}: named as let be, but nothing there needs it; take it off the list"
            )),
            (_, 0) => None,
            (covered, lines) if covered == lines => None,
            (covered, lines) => Some(format!(
                "{said}: let be for {lines} line(s), but {covered} lines match; name each"
            )),
        }
    });
    let bare = known
        .iter()
        .filter(|known| known.why.split_whitespace().count() < 3)
        .map(|known| format!("{}: let be with no reason", known.said()));
    loose.chain(idle).chain(bare).collect()
}

/// Every place `needle` is in `text` as whole words: not the start
/// or the end of a longer name. (`unsafe` is not found in
/// `unsafe_code`; `.ok()` is found after any name.)
pub(crate) fn places(text: &str, needle: &str) -> Vec<usize> {
    let bytes = text.as_bytes();
    let word_at = |at: Option<usize>| {
        at.and_then(|at| bytes.get(at))
            .is_some_and(|byte| is_word(char::from(*byte)))
    };
    let starts_with_word = needle.chars().next().is_some_and(is_word);
    let ends_with_word = needle.chars().next_back().is_some_and(is_word);
    text.match_indices(needle)
        .map(|(at, _)| at)
        .filter(|at| !(starts_with_word && word_at(at.checked_sub(1))))
        .filter(|at| !(ends_with_word && word_at(Some(at + needle.len()))))
        .collect()
}

/// The files of Flux itself: all but this crate, which is the rules.
pub(crate) fn flux_files() -> impl Iterator<Item = &'static SourceFile> {
    Tree::here()
        .files
        .iter()
        .filter(|file| !file.name.starts_with("crates/flux-rules/"))
}

/// Every place any of `needles` is in the file's shipped code (or in
/// all of its code, with `tests_too`), in order.
pub(crate) fn uses(file: &SourceFile, needles: &[&str], tests_too: bool) -> Vec<(usize, String)> {
    let mut found: Vec<(usize, String)> = needles
        .iter()
        .flat_map(|needle| {
            places(file.squeezed.text(), needle)
                .into_iter()
                .map(move |at| (at, format!("`{needle}`")))
        })
        .filter(|(at, _)| tests_too || !file.in_tests(*at))
        .collect();
    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(file: &str, text: &str) -> Found {
        Found {
            file: file.to_string(),
            line: 7,
            text: text.to_string(),
            func: "make".to_string(),
            what: "`x`".to_string(),
        }
    }

    #[test]
    fn a_needle_is_found_as_whole_words() {
        assert_eq!(places("unsafe{a}", "unsafe"), [0]);
        assert_eq!(places("#[expect(unsafe_code)]", "unsafe"), [0usize; 0]);
        assert_eq!(places("not_unsafe{a}", "unsafe"), [0usize; 0]);
        assert_eq!(places("a.ok();b.ok()", ".ok()"), [1, 8]);
        assert_eq!(places("std::fs::write(a)", "fs::write"), [5]);
        assert_eq!(places("dfs::write(a)", "fs::write"), [0usize; 0]);
        assert_eq!(places("fs::write_all(a)", "fs::write"), [0usize; 0]);
    }

    #[test]
    fn what_is_found_is_a_fault_unless_named() {
        let found = [
            found("crates/flux-x/src/a.rs", "let a = one();"),
            found("crates/flux-x/src/b/c.rs", "let b = two();"),
        ];
        assert_eq!(
            faults(&found, &[]),
            [
                "crates/flux-x/src/a.rs:7: `x`: let a = one();",
                "crates/flux-x/src/b/c.rs:7: `x`: let b = two();"
            ]
        );
        let named = [
            line("crates/flux-x/src/a.rs", "one()", "it must be so"),
            file("crates/flux-x/src/b/", "the whole folder may"),
        ];
        assert_eq!(faults(&found, &named), [""; 0]);
        let wrong_line = [
            line("crates/flux-x/src/a.rs", "three()", "it must be so"),
            file("crates/flux-x/src/b/", "the whole folder may"),
        ];
        assert_eq!(faults(&found, &wrong_line).len(), 2);
    }

    #[test]
    fn an_exception_nothing_needs_is_a_fault_and_so_is_one_with_no_reason() {
        let found = [found("crates/flux-x/src/a.rs", "let a = one();")];
        let stale = [
            file("crates/flux-x/src/a.rs", "it must be so"),
            file("crates/flux-x/src/gone.rs", "it must be so"),
        ];
        assert_eq!(
            faults(&found, &stale),
            [
                "crates/flux-x/src/gone.rs ``: named as let be, but nothing there needs it; take it off the list"
            ]
        );
        let bare = [file("crates/flux-x/src/a.rs", "because")];
        assert_eq!(
            faults(&found, &bare),
            ["crates/flux-x/src/a.rs ``: let be with no reason"]
        );
    }

    #[test]
    fn an_exception_for_a_line_is_for_just_so_many_lines() {
        let at = |line: usize| Found {
            line,
            ..found("crates/flux-x/src/a.rs", "let a = one();")
        };
        let one = [line("crates/flux-x/src/a.rs", "one()", "it must be so")];
        assert_eq!(faults(&[at(7)], &one), [""; 0]);
        // Twice on one line is one line.
        assert_eq!(faults(&[at(7), at(7)], &one), [""; 0]);
        assert_eq!(
            faults(&[at(7), at(9)], &one),
            ["crates/flux-x/src/a.rs `one()`: let be for 1 line(s), but 2 lines match; name each"]
        );
        let two = [one[0].times(2)];
        assert_eq!(faults(&[at(7), at(9)], &two), [""; 0]);
        assert_eq!(faults(&[at(7)], &two).len(), 1);
    }

    #[test]
    fn an_exception_may_be_for_one_function() {
        let found = [found("crates/flux-x/src/a.rs", "let a = one();")];
        let make = [function("crates/flux-x/src/a.rs", "make", "it must be so")];
        assert_eq!(faults(&found, &make), [""; 0]);
        let other = [line("crates/flux-x/src/a.rs", "one()", "it must be so").within("other")];
        assert_eq!(
            faults(&found, &other),
            [
                "crates/flux-x/src/a.rs:7: `x`: let a = one();",
                "crates/flux-x/src/a.rs fn other `one()`: named as let be, but nothing there needs it; take it off the list"
            ]
        );
    }
}
