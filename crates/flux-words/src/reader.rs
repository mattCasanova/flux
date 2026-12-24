use std::mem;

use crate::constants::{
    ESCAPED_IN_DOUBLE, HAS_PATTERNS, HERE_TEXT, HERE_TEXT_LESS_ITS_TABS, JOINS_ON, REDIRECTIONS,
};
use crate::cursor::{Cursor, TextDue};
use crate::roles::{Redirected, Roles, is_assignment};
use crate::token::{Part, Piece, Quote, Role, Token, TokenKind, Word, literal};

// The tokens of a whole line, or of several, in order, read as a POSIX shell
// reads it. What is inside a `$(…)` is one piece of the word it is in.
#[must_use]
pub fn tokens(line: &str) -> Vec<Token> {
    let mut reader = Reader::over(line);
    while reader.step() {}
    reader.end_word(line.len());
    while let Some(inner) = reader.outer.pop() {
        reader.back_to(inner, line.len());
        reader.end_word(line.len());
    }
    reader.level.tokens
}

// One walk along a line. A `$(…)` in it is a level of its own, and those it
// is in are kept in a list: however deep they go, nothing calls itself.
pub(crate) struct Reader<'line> {
    pub(crate) cursor: Cursor<'line>,
    pub(crate) level: Level,
    pub(crate) outer: Vec<Outer>,
    // What ends each text a `<<` takes, from the next line on.
    texts_due: Vec<TextDue>,
}

#[derive(Default)]
pub(crate) struct Level {
    pub(crate) tokens: Vec<Token>,
    pub(crate) word: Option<Unfinished>,
    pub(crate) quote: Quote,
    // How many `(` are open.
    groups: usize,
    pub(crate) roles: Roles,
}

pub(crate) struct Unfinished {
    pub(crate) starts: usize,
    pub(crate) pieces: Vec<Piece>,
}

pub(crate) struct Outer {
    level: Level,
    // Where the sign that opened the inner one is, and what is after it.
    opened: usize,
    inside: usize,
}

impl<'line> Reader<'line> {
    pub(crate) fn over(line: &'line str) -> Self {
        Self {
            cursor: Cursor::new(line),
            level: Level::default(),
            outer: Vec::new(),
            texts_due: Vec::new(),
        }
    }

    // False at the line's end.
    pub(crate) fn step(&mut self) -> bool {
        let at = self.cursor.at;
        let Some(character) = self.cursor.next() else {
            return false;
        };
        let quote = self.level.quote;
        match (quote, character) {
            (Quote::None, _) => self.bare(at, character),
            (Quote::Single | Quote::Dollar, '\'') | (Quote::Double, '"') => {
                self.level.quote = Quote::None;
            }
            (Quote::Double, '$' | '`') if self.expands(at, character) => {}
            (Quote::Double, '\\') if self.cursor.takes("\n") => {}
            (Quote::Double, '\\') => {
                let escaped = self
                    .cursor
                    .peek()
                    .filter(|next| ESCAPED_IN_DOUBLE.contains(next));
                self.cursor.at += escaped.map_or(0, char::len_utf8);
                self.push(at, Part::Char(escaped.unwrap_or(character)));
            }
            (Quote::Dollar, '\\') => {
                let part = match self.cursor.next() {
                    Some(itself @ ('\\' | '\'' | '"')) => Part::Char(itself),
                    Some(_) | None => Part::Expansion,
                };
                self.push(at, part);
            }
            (Quote::Single | Quote::Double | Quote::Dollar, _) => {
                self.push(at, Part::Char(character));
            }
        }
        let is_itself = quote == Quote::Single || (quote == Quote::None && character == '\\');
        let ends_in_a_backslash = character == '\\'
            && quote != Quote::Single
            && self.cursor.at == at + 1
            && self.cursor.at == self.cursor.end();
        if ends_in_a_backslash || (!is_itself && self.cursor.recalls_from(at)) {
            self.cursor.is_sure = false;
        }
        true
    }

    // Where no quote is open. Of the blanks only these end a word: any other
    // is a character of it, as it is to a shell.
    fn bare(&mut self, at: usize, character: char) {
        match character {
            '\\' => self.escaped(at),
            '\'' => self.opens_quote(at, Quote::Single),
            '"' => self.opens_quote(at, Quote::Double),
            '$' if self.cursor.takes("'") => self.opens_quote(at, Quote::Dollar),
            '$' | '`' if self.expands(at, character) => {}
            ' ' | '\t' => self.end_word(at),
            '\n' => self.line_end(at),
            '&' if self.cursor.peek() == Some('>') => {
                self.end_word(at);
                self.cursor.at += 1;
                self.redirects(at, self.cursor.at - 1);
            }
            ';' | '&' | '|' => self.joins(at),
            '(' => self.opens(at),
            ')' => self.closes(at),
            '<' | '>' if self.cursor.takes("(") => self.goes_in(at),
            '<' | '>' => self.redirects_from(at),
            '#' if self.level.word.is_none() => {
                // Zsh at a prompt takes it for a word, with quotes in it.
                self.cursor.is_sure = false;
                self.cursor.passes_line();
                self.token(at, TokenKind::Comment);
            }
            _ => {
                // At a line's start it changes the last command.
                self.cursor.is_sure &= character != '^' || !self.starts_a_line(at);
                self.push(at, Part::Char(character));
            }
        }
    }

    fn starts_a_line(&self, at: usize) -> bool {
        at == 0 || self.cursor.typed(0..at).ends_with('\n')
    }

    // A backslash before a line's end joins the two lines, and one at the
    // caret has nothing to escape yet.
    fn escaped(&mut self, at: usize) {
        if self.cursor.takes("\n") {
            return;
        }
        match self.cursor.next() {
            Some(character) => {
                self.push(at, Part::Char(character));
                let pieces = self.level.word.as_mut().map(|word| &mut word.pieces);
                if let Some(piece) = pieces.and_then(|pieces| pieces.last_mut()) {
                    piece.is_escaped = true;
                }
            }
            None => {
                self.begin(at);
            }
        }
    }

    // After a `$` or a backtick, in double quotes or in none. False where
    // the `$` is only itself.
    fn expands(&mut self, at: usize, sign: char) -> bool {
        if sign == '`' {
            let inside = self.cursor.at;
            let ends = self.cursor.passes_backticks();
            self.push(at, Part::Command(inside..ends));
            return true;
        }
        if self.cursor.passes_expansion() {
            self.push(at, Part::Expansion);
        } else if self.cursor.takes("(") {
            self.goes_in(at);
        } else {
            // An old sum of zsh's and bash's.
            self.cursor.is_sure &= self.cursor.peek() != Some('[');
            return false;
        }
        true
    }

    fn joins(&mut self, at: usize) {
        self.end_word(at);
        let sign = self.cursor.typed(at..self.cursor.end());
        if JOINS_ON.iter().any(|joins| sign.starts_with(joins)) {
            self.cursor.at += 1;
        }
        self.level.roles.next_command();
        self.token(at, TokenKind::Joins);
    }

    fn opens(&mut self, at: usize) {
        if self.level.word.is_none() && self.cursor.takes("(") {
            self.cursor.passes_brackets();
            self.push(at, Part::Expansion);
            return;
        }
        let word = self.level.word.as_ref().map(|word| word.pieces.as_slice());
        let is_of_values = word.is_some_and(|pieces| {
            is_assignment(pieces) && pieces.last().is_some_and(|last| last.is_bare('='))
        });
        self.end_word(at);
        self.level.groups += 1;
        self.level.roles.next_command();
        if is_of_values {
            self.level.roles.opens_brackets_of_values();
        }
        self.token(at, TokenKind::Opens);
    }

    fn closes(&mut self, at: usize) {
        self.end_word(at);
        if self.level.groups == 0
            && let Some(outer) = self.outer.pop()
        {
            self.cursor.is_sure &= self.texts_due.is_empty();
            self.back_to(outer, at);
            return;
        }
        self.level.groups = self.level.groups.saturating_sub(1);
        self.level.roles.next_command();
        self.token(at, TokenKind::Closes);
    }

    // A number just before the sign says what is redirected, and is its.
    fn redirects_from(&mut self, at: usize) {
        let typed = |word: &Unfinished| self.cursor.typed(word.starts..at);
        let number = self.level.word.take_if(|word| {
            let typed = typed(word);
            !typed.is_empty() && typed.chars().all(|digit| digit.is_ascii_digit())
        });
        self.end_word(at);
        self.redirects(number.map_or(at, |number| number.starts), at);
    }

    // The sign itself is at `sign`, and what belongs to it starts before.
    fn redirects(&mut self, starts: usize, sign: usize) {
        let signs = self.cursor.typed(sign..self.cursor.end());
        let found = REDIRECTIONS.iter().find(|found| signs.starts_with(**found));
        let is_text = found.is_some_and(|found| HERE_TEXT.contains(found));
        self.cursor.at = sign + found.map_or(1, |found| found.len());
        self.level.roles.redirects(if is_text {
            Redirected::HereText
        } else {
            Redirected::To
        });
        self.token(starts, TokenKind::Redirects);
    }

    fn line_end(&mut self, at: usize) {
        self.end_word(at);
        self.level.roles.line_end();
        self.token(at, TokenKind::LineEnd);
        for due in mem::take(&mut self.texts_due) {
            // Where it ends is told otherwise with a backslash or a `$`.
            self.cursor.is_sure = false;
            let starts = self.cursor.passes_text(&due);
            self.token(starts, TokenKind::HereText);
        }
    }

    fn goes_in(&mut self, at: usize) {
        self.begin(at);
        self.outer.push(Outer {
            level: mem::take(&mut self.level),
            opened: at,
            inside: self.cursor.at,
        });
    }

    pub(crate) fn back_to(&mut self, outer: Outer, ends: usize) {
        self.level = outer.level;
        self.push(outer.opened, Part::Command(outer.inside..ends));
    }

    fn opens_quote(&mut self, at: usize, quote: Quote) {
        self.begin(at);
        self.level.quote = quote;
    }

    pub(crate) fn begin(&mut self, at: usize) -> &mut Unfinished {
        self.level.word.get_or_insert_with(|| Unfinished {
            starts: at,
            pieces: Vec::new(),
        })
    }

    fn push(&mut self, from: usize, part: Part) {
        let piece = Piece {
            at: from..self.cursor.at,
            quote: self.level.quote,
            is_escaped: false,
            part,
        };
        self.begin(from).pieces.push(piece);
    }

    fn token(&mut self, from: usize, kind: TokenKind) {
        self.level.tokens.push(Token {
            at: from..self.cursor.at,
            kind,
        });
    }

    pub(crate) fn end_word(&mut self, at: usize) {
        let Some(Unfinished { starts, pieces }) = self.level.word.take() else {
            return;
        };
        let role = self.level.roles.of_word(&pieces);
        if role == Role::Command && literal(&pieces).as_deref() == Some(HAS_PATTERNS) {
            self.cursor.is_sure = false;
        }
        if role == Role::EndsHereText {
            self.text_is_due(starts, at, &pieces);
        }
        self.level.tokens.push(Token {
            at: starts..at,
            kind: TokenKind::Word(Word {
                role,
                pieces,
                open: self.level.quote,
            }),
        });
    }

    fn text_is_due(&mut self, starts: usize, ends: usize, pieces: &[Piece]) {
        let sign = self.level.tokens.last();
        let sign = sign.map(|sign| self.cursor.typed(sign.at.clone()));
        let as_typed = || self.cursor.typed(starts..ends).to_owned();
        self.texts_due.push(TextDue {
            ends_at: literal(pieces).unwrap_or_else(as_typed),
            less_its_tabs: sign.is_some_and(|sign| sign.ends_with(HERE_TEXT_LESS_ITS_TABS)),
        });
    }
}
