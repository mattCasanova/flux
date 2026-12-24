use crate::constants::{KEYWORDS, RUNNERS};
use crate::token::{Part, Piece, Quote, Role, literal};

// A command that runs the one after it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Runner {
    pub(crate) name: &'static str,
    // Its options of one letter that take a value, and its long ones.
    pub(crate) letters: &'static str,
    pub(crate) long: &'static [&'static str],
}

// Which word is the command, told as the words and signs of one command
// line go by.
#[derive(Debug, Default)]
pub(crate) struct Roles {
    next: Next,
    redirected: Option<Redirected>,
}

#[derive(Clone, Copy, Debug, Default)]
enum Next {
    #[default]
    Command,
    AfterRunner(&'static Runner),
    ValueFor(&'static Runner),
    Argument,
    InBrackets,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Redirected {
    To,
    HereText,
}

impl Roles {
    pub(crate) fn of_word(&mut self, pieces: &[Piece]) -> Role {
        match self.redirected.take() {
            Some(Redirected::To) => return Role::Target,
            Some(Redirected::HereText) => return Role::EndsHereText,
            None => {}
        }
        let runner = match self.next {
            Next::Argument => return Role::Argument,
            Next::InBrackets => return Role::Value,
            Next::ValueFor(runner) => {
                self.next = Next::AfterRunner(runner);
                return Role::OfARunner;
            }
            Next::AfterRunner(runner) => Some(runner),
            Next::Command => None,
        };
        if is_assignment(pieces) {
            return Role::Assignment;
        }
        let text = literal(pieces);
        if let (Some(runner), Some(text)) = (runner, &text)
            && text.starts_with('-')
        {
            if runner.takes_a_value_after(text) {
                self.next = Next::ValueFor(runner);
            }
            return Role::OfARunner;
        }
        if text.as_deref().is_some_and(|text| KEYWORDS.contains(&text)) {
            self.next = Next::Command;
            return Role::Keyword;
        }
        if let Some(found) = RUNNERS
            .iter()
            .find(|found| text.as_deref() == Some(found.name))
        {
            self.next = Next::AfterRunner(found);
            return Role::Runner;
        }
        self.next = Next::Argument;
        Role::Command
    }

    pub(crate) const fn redirects(&mut self, to: Redirected) {
        self.redirected = Some(to);
    }

    // `;`, `|`, `(`, `)` and their kin.
    pub(crate) const fn next_command(&mut self) {
        self.next = Next::Command;
        self.redirected = None;
    }

    // It ends no brackets of `name=( )`.
    pub(crate) const fn line_end(&mut self) {
        if !matches!(self.next, Next::InBrackets) {
            self.next_command();
        }
    }

    pub(crate) const fn opens_brackets_of_values(&mut self) {
        self.next = Next::InBrackets;
    }
}

impl Runner {
    // Letters may be typed together, and a value be joined on to its option:
    // `-nu root` leaves `root` to come, and `-uroot` nothing.
    fn takes_a_value_after(&self, option: &str) -> bool {
        if option.starts_with("--") {
            return self.long.contains(&option);
        }
        let mut letters = option.chars().skip(1);
        letters.any(|letter| self.letters.contains(letter)) && letters.next().is_none()
    }
}

// `NAME=value`, `NAME+=value` or `NAME[index]=value`, whose name and sign
// are typed bare. What is in the index is not looked at.
pub(crate) fn is_assignment(pieces: &[Piece]) -> bool {
    let Some(sign) = pieces.iter().position(|piece| piece.is_bare('=')) else {
        return false;
    };
    let name = pieces.get(..sign).unwrap_or_default();
    let name = match name.split_last() {
        Some((last, before)) if last.is_bare('+') => before,
        _ => name,
    };
    let name = match name.iter().position(|piece| piece.is_bare('[')) {
        Some(index) if name.last().is_some_and(|last| last.is_bare(']')) => {
            name.get(..index).unwrap_or_default()
        }
        _ => name,
    };
    let is_of_a_name = |piece: &Piece| match piece.part {
        Part::Char(character) => {
            piece.quote == Quote::None
                && !piece.is_escaped
                && (character.is_ascii_alphanumeric() || character == '_')
        }
        Part::Expansion | Part::Command(_) => false,
    };
    let starts_with_a_digit = |first: &Piece| match first.part {
        Part::Char(character) => character.is_ascii_digit(),
        Part::Expansion | Part::Command(_) => false,
    };
    name.first()
        .is_some_and(|first| !starts_with_a_digit(first))
        && name.iter().all(is_of_a_name)
}
