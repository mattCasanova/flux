use std::ops::Range;

use crate::constants::{NO_HISTORY_AFTER, NOT_IN_A_PLAIN_VARIABLE, NOT_IN_A_SUM, SHELLS_OWN};

// Where in a line the walk is, and what it passes over whole.
pub(crate) struct Cursor<'line> {
    line: &'line str,
    pub(crate) at: usize,
    // Whether all it has passed is read so by every shell, at a prompt too.
    // Once it is not, nothing after it can be known.
    pub(crate) is_sure: bool,
}

// What ends a text that a `<<` takes.
pub(crate) struct TextDue {
    pub(crate) ends_at: String,
    pub(crate) less_its_tabs: bool,
}

impl<'line> Cursor<'line> {
    pub(crate) const fn new(line: &'line str) -> Self {
        Self {
            line,
            at: 0,
            is_sure: true,
        }
    }

    pub(crate) const fn end(&self) -> usize {
        self.line.len()
    }

    // What is typed there, or nothing where no such part is.
    pub(crate) fn typed(&self, at: Range<usize>) -> &'line str {
        self.line.get(at).unwrap_or_default()
    }

    pub(crate) fn ahead(&self) -> &'line str {
        self.line.get(self.at..).unwrap_or_default()
    }

    pub(crate) fn peek(&self) -> Option<char> {
        self.ahead().chars().next()
    }

    pub(crate) fn next(&mut self) -> Option<char> {
        let next = self.peek()?;
        self.at += next.len_utf8();
        Some(next)
    }

    pub(crate) fn takes(&mut self, text: &str) -> bool {
        let is_next = self.ahead().starts_with(text);
        if is_next {
            self.at += text.len();
        }
        is_next
    }

    // To the end of a sum, two brackets of which are open. What is in it is
    // no command line: `<<` moves bits there. One that does not end in two
    // is a command in brackets, and is read otherwise.
    pub(crate) fn passes_brackets(&mut self) {
        let starts = self.at;
        let mut open = 2_usize;
        while open > 0 {
            match self.next() {
                Some('(') => open += 1,
                Some(')') => open -= 1,
                Some(_) => {}
                None => break,
            }
        }
        let sum = self.typed(starts..self.at);
        self.is_sure &= open == 0 && sum.ends_with("))") && !sum.contains(NOT_IN_A_SUM);
    }

    fn passes_braces(&mut self) {
        let is_closed = self.ahead().contains('}');
        let inside = self.ahead().split('}').next().unwrap_or_default();
        self.is_sure &= is_closed && !inside.contains(NOT_IN_A_PLAIN_VARIABLE);
        self.at += inside.len() + usize::from(is_closed);
    }

    // To the backtick that closes the pair, whatever quotes are between, as
    // a shell looks for it. Where it is.
    pub(crate) fn passes_backticks(&mut self) -> usize {
        while let Some(character) = self.next() {
            match character {
                '`' => return self.at - 1,
                '\\' => {
                    self.next();
                }
                _ => {}
            }
        }
        self.is_sure = false;
        self.at
    }

    // Whether what was typed from there holds a `!` that a shell at a prompt
    // puts an old command in the place of.
    pub(crate) fn recalls_from(&self, from: usize) -> bool {
        let ends_no_sign = |at: usize| {
            let next = self.typed(at + 1..self.end()).chars().next();
            next.is_some_and(|next| !NO_HISTORY_AFTER.contains(&next))
        };
        let passed = self.typed(from..self.at).match_indices('!');
        passed.map(|(at, _)| from + at).any(ends_no_sign)
    }

    // What follows a `$` and only the shell can say: a sum, `{…}`, a name,
    // or a variable of the shell's own. False where none does.
    pub(crate) fn passes_expansion(&mut self) -> bool {
        if self.takes("((") {
            self.passes_brackets();
            return true;
        }
        if self.takes("{") {
            self.passes_braces();
            return true;
        }
        let after = self.ahead();
        let ends = after.find(|next: char| !next.is_ascii_alphanumeric() && next != '_');
        let length = if after.starts_with(|next| SHELLS_OWN.contains(next)) {
            1
        } else {
            ends.unwrap_or(after.len())
        };
        self.at += length;
        length > 0
    }

    pub(crate) fn passes_line(&mut self) {
        let ends = self.ahead().find('\n');
        self.at = ends.map_or(self.line.len(), |length| self.at + length);
    }

    // Up to the line that is what ends it. That line's own end is left to be
    // read, but where another text follows. Where the text starts.
    pub(crate) fn passes_text(&mut self, due: &TextDue) -> usize {
        if !self.typed(0..self.at).ends_with('\n') {
            self.takes("\n");
        }
        let starts = self.at;
        while !self.ahead().is_empty() {
            let line = self.ahead().split('\n').next().unwrap_or_default();
            self.at += line.len();
            let line = if due.less_its_tabs {
                line.trim_start_matches('\t')
            } else {
                line
            };
            if line == due.ends_at {
                break;
            }
            self.takes("\n");
        }
        starts
    }
}
