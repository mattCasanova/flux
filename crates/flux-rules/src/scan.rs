//! Rust source as the rules read it.
//!
//! A rule that looks for a word must not find it in a comment or a
//! string. [`code`] turns both to spaces and leaves the rest, line
//! for line. [`Squeezed`] is that code with the white space taken
//! out, so `# [ cfg ( test ) ]` and `#[cfg(test)]` read the same.

use std::ops::Range;

use crate::attrs;

mod tests;

/// `text` with every comment, and the inside of every string and
/// char literal, turned to spaces. Line breaks stay where they were.
pub(crate) fn code(text: &str) -> String {
    let mut scan = Scan {
        chars: text.chars().collect(),
        at: 0,
        out: String::with_capacity(text.len()),
    };
    while let Some(c) = scan.peek(0) {
        match (c, scan.peek(1)) {
            ('/', Some('/')) => scan.line_comment(),
            ('/', Some('*')) => scan.block_comment(),
            ('"', _) => scan.string(),
            ('\'', _) => scan.quote(),
            _ if is_word(c) => scan.word(),
            _ => scan.keep(1),
        }
    }
    scan.out
}

pub(crate) const fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

struct Scan {
    chars: Vec<char>,
    at: usize,
    out: String,
}

impl Scan {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.at + ahead).copied()
    }

    /// Copy the next `count` characters out.
    fn keep(&mut self, count: usize) {
        for _ in 0..count {
            let Some(c) = self.peek(0) else { return };
            self.out.push(c);
            self.at += 1;
        }
    }

    /// Put spaces out for the next `count` characters, keeping line
    /// breaks.
    fn blank(&mut self, count: usize) {
        for _ in 0..count {
            let Some(c) = self.peek(0) else { return };
            self.out.push(if c == '\n' { '\n' } else { ' ' });
            self.at += 1;
        }
    }

    fn line_comment(&mut self) {
        while self.peek(0).is_some_and(|c| c != '\n') {
            self.blank(1);
        }
    }

    /// A `/* … */` comment, which may hold others.
    fn block_comment(&mut self) {
        let mut depth = 0usize;
        while let Some(c) = self.peek(0) {
            match (c, self.peek(1)) {
                ('/', Some('*')) => {
                    depth += 1;
                    self.blank(2);
                }
                ('*', Some('/')) => {
                    depth -= 1;
                    self.blank(2);
                    if depth == 0 {
                        return;
                    }
                }
                _ => self.blank(1),
            }
        }
    }

    /// A `"…"` string: the quotes stay, what is between them goes.
    fn string(&mut self) {
        self.keep(1);
        self.blank_to_closing('"');
    }

    /// Blank up to the closing `quote` and keep it. A backslash
    /// takes the character after it along.
    fn blank_to_closing(&mut self, quote: char) {
        while let Some(c) = self.peek(0) {
            if c == quote {
                self.keep(1);
                return;
            }
            self.blank(if c == '\\' { 2 } else { 1 });
        }
    }

    /// A `'`: the start of a char literal (`'a'`, `'\n'`), or of a
    /// lifetime (`'a`), which is left as it is.
    fn quote(&mut self) {
        let escaped = self.peek(1) == Some('\\');
        let one_char = self.peek(1) != Some('\'') && self.peek(2) == Some('\'');
        self.keep(1);
        if escaped || one_char {
            self.blank_to_closing('\'');
        }
    }

    /// A name, a keyword or a number. `r`, `br` and `cr` may start a
    /// raw string.
    fn word(&mut self) {
        let start = self.at;
        while self.peek(0).is_some_and(is_word) {
            self.keep(1);
        }
        let word: String = self
            .chars
            .get(start..self.at)
            .unwrap_or(&[])
            .iter()
            .collect();
        if matches!(word.as_str(), "r" | "br" | "cr") {
            self.raw_string();
        }
    }

    /// `#"…"#` with any number of `#`, after its `r`. Anything else
    /// (`r#name`) is left for the caller.
    fn raw_string(&mut self) {
        let ahead = self.chars.iter().skip(self.at);
        let hashes = ahead.take_while(|c| **c == '#').count();
        if self.peek(hashes) != Some('"') {
            return;
        }
        self.keep(hashes + 1);
        while self.peek(0).is_some() {
            let closes =
                self.peek(0) == Some('"') && (1..=hashes).all(|n| self.peek(n) == Some('#'));
            if closes {
                self.keep(hashes + 1);
                return;
            }
            self.blank(1);
        }
    }
}

/// Code with its white space taken out, and the line each character
/// came from. One space is kept between two words (`mod a`), so a
/// word still ends where it did.
#[derive(Debug, Default)]
pub(crate) struct Squeezed {
    text: String,
    lines: Vec<usize>,
}

impl Squeezed {
    /// Squeeze `code`, which [`code`] has already been through.
    pub(crate) fn of(code: &str) -> Self {
        let mut squeezed = Self::default();
        let mut gap = false;
        let mut line = 1;
        for c in code.chars() {
            if c.is_whitespace() {
                gap = true;
                line += usize::from(c == '\n');
                continue;
            }
            // Only ASCII is kept, so a place in the text is a byte.
            let c = if c.is_ascii() { c } else { '_' };
            if gap && is_word(c) && squeezed.text.chars().next_back().is_some_and(is_word) {
                squeezed.push(' ', line);
            }
            squeezed.push(c, line);
            gap = false;
        }
        squeezed
    }

    fn push(&mut self, c: char, line: usize) {
        self.text.push(c);
        self.lines.push(line);
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    pub(crate) fn slice(&self, range: Range<usize>) -> &str {
        self.text.get(range).unwrap_or("")
    }

    /// The line (counted from 1) the character at `at` is on.
    pub(crate) fn line(&self, at: usize) -> usize {
        self.lines.get(at).copied().unwrap_or(0)
    }

    fn word_ends_at(&self, at: usize) -> bool {
        let before = at
            .checked_sub(1)
            .and_then(|at| self.text.as_bytes().get(at));
        before.is_some_and(|byte| is_word(char::from(*byte)))
    }

    /// Every place `needle` starts, not counting one in the middle
    /// of a longer word (`include!` is not found in `my_include!`).
    pub(crate) fn finds(&self, needle: &str) -> Vec<usize> {
        self.text
            .match_indices(needle)
            .map(|(at, _)| at)
            .filter(|at| !self.word_ends_at(*at))
            .collect()
    }

    /// Where the bracket opened at `open` is closed.
    pub(crate) fn closing(&self, open: usize) -> Option<usize> {
        let bytes = self.text.as_bytes();
        let (up, down) = match bytes.get(open)? {
            b'[' => (b'[', b']'),
            b'{' => (b'{', b'}'),
            b'(' => (b'(', b')'),
            _ => return None,
        };
        let mut depth = 0usize;
        for (at, byte) in bytes.iter().enumerate().skip(open) {
            if *byte == up {
                depth += 1;
            } else if *byte == down {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
            }
        }
        None
    }

    /// Every attribute, `#[…]` and `#![…]`, as the text it covers.
    pub(crate) fn attributes(&self) -> Vec<Range<usize>> {
        let bytes = self.text.as_bytes();
        self.text
            .match_indices('#')
            .filter_map(|(at, _)| {
                let open = at + 1 + usize::from(bytes.get(at + 1) == Some(&b'!'));
                let end = (bytes.get(open) == Some(&b'[')).then(|| self.closing(open))??;
                Some(at..end + 1)
            })
            .collect()
    }

    /// The attributes, each as its text.
    pub(crate) fn attribute_texts(&self) -> Vec<(usize, &str)> {
        self.attributes()
            .into_iter()
            .map(|range| (range.start, self.slice(range)))
            .collect()
    }

    /// Past any attributes that start at `at`.
    pub(crate) fn past_attributes(&self, mut at: usize) -> usize {
        while self.slice(at..self.text.len()).starts_with("#[") {
            match self.closing(at + 1) {
                Some(end) => at = end + 1,
                None => return self.text.len(),
            }
        }
        at
    }

    /// Where the item that starts at `from` (after its attributes)
    /// ends: past its `;`, or past the brace that closes its body.
    /// `from` itself if what starts there is not an item (a field, a
    /// statement, a match arm): nothing is taken on trust.
    fn item_end(&self, from: usize) -> usize {
        let start = self.past_attributes(from);
        if !starts_item(self.slice(start..self.text.len())) {
            return from;
        }
        let mut depth = 0usize;
        for (at, byte) in self.text.bytes().enumerate().skip(start) {
            match byte {
                b'(' | b'[' => depth += 1,
                b')' | b']' => depth = depth.saturating_sub(1),
                b';' if depth == 0 => return at + 1,
                b'{' if depth == 0 => {
                    return self.closing(at).map_or(self.text.len(), |end| end + 1);
                }
                _ => {}
            }
        }
        self.text.len()
    }

    /// Whether the file says, in the attributes it opens with, that
    /// all of it is test code (`#![cfg(test)]`). The same words
    /// further down, inside a module, say it of that module only.
    pub(crate) fn opens_as_all_tests(&self) -> bool {
        let mut at = 0;
        while self.slice(at..self.text.len()).starts_with("#![") {
            let Some(end) = self.closing(at + 2) else {
                return false;
            };
            if attrs::is_test_mark(self.slice(at..end + 1)) {
                return true;
            }
            at = end + 1;
        }
        false
    }

    /// The checks made when the crate is built, which stop nothing
    /// that runs: each `const _: () = …;`, whole.
    pub(crate) fn build_time_checks(&self) -> Vec<Range<usize>> {
        let opener = "const _:()=";
        self.finds(opener)
            .into_iter()
            .map(|at| {
                let value = at + opener.len();
                let end = match self.text.as_bytes().get(value) {
                    Some(b'{') => self.closing(value),
                    _ => self
                        .slice(value..self.text.len())
                        .find(';')
                        .map(|end| value + end),
                };
                at..end.map_or(self.text.len(), |end| end + 1)
            })
            .collect()
    }

    /// The code on the same line as the place `at`, from there on.
    pub(crate) fn rest_of_line(&self, at: usize) -> &str {
        let line = self.line(at);
        let end = (at..self.text.len()).find(|next| self.line(*next) != line);
        self.slice(at..end.unwrap_or(self.text.len())).trim_end()
    }

    /// The parts of the file that are only built for tests: each
    /// item marked `#[test]` or with a `cfg` that is only true in a
    /// test build (`attrs::is_test_mark`), mark included.
    pub(crate) fn test_regions(&self) -> Vec<Range<usize>> {
        self.attribute_texts()
            .into_iter()
            .filter(|(_, text)| text.starts_with("#[") && attrs::is_test_mark(text))
            .map(|(at, text)| at..self.item_end(at + text.len()))
            .collect()
    }
}

/// `rest` with a leading `pub` or `pub(…)` taken off.
fn without_visibility(rest: &str) -> &str {
    let Some(after) = rest.strip_prefix("pub") else {
        return rest;
    };
    let after = match after.strip_prefix('(') {
        Some(inside) => inside.split_once(')').map_or("", |(_, after)| after),
        None => after,
    };
    after.trim_start()
}

/// Whether `rest` starts an item: something with a body or a `;` of
/// its own, which a `#[cfg(test)]` above it covers whole.
fn starts_item(rest: &str) -> bool {
    const KINDS: [&str; 14] = [
        "mod ",
        "fn ",
        "impl",
        "use ",
        "const ",
        "static ",
        "struct ",
        "enum ",
        "trait ",
        "type ",
        "async ",
        "unsafe ",
        "extern",
        "macro_rules!",
    ];
    let rest = without_visibility(rest);
    KINDS.iter().any(|kind| rest.starts_with(kind))
}
