//! The command line up to the cursor, read as a POSIX shell reads
//! it: which simple command the cursor is in, the command it runs,
//! and the word being typed with its quoting taken off.
//!
//! Backslashes, single quotes and double quotes are honoured (in
//! double quotes only `\`, `$`, a backtick and `"` are special). A
//! command ends at an unquoted `;`, `|`, `&`, `(`, `)`, newline, and
//! where `$(` or a backtick opens another. zsh and bash read these
//! forms as POSIX does; fish does not in every case.

/// The quote that is open at a place in the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Quote {
    /// None: a backslash escapes one character.
    #[default]
    None,
    /// `'…`: everything is itself until the next `'`.
    Single,
    /// `"…`: variables are filled in, and `\` escapes `\ " $` and a
    /// backtick.
    Double,
}

/// One part of a word's value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Part {
    /// A character, its quoting taken off.
    Char(char),
    /// `$NAME` or `${NAME}`: the variable's name.
    Var(String),
    /// A `$` form that is not a plain variable (`$$`, `$1`, `$?`,
    /// `${X:-y}`, an unclosed `${X`): what it holds is the shell's
    /// to say.
    NoVar,
}

/// A part of a word and how it was typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Piece {
    /// The quote it was typed inside.
    pub(super) quote: Quote,
    /// It was typed after a backslash, outside quotes.
    pub(super) escaped: bool,
    pub(super) part: Part,
}

/// Where a word's last slash is: what is before it is a folder, kept
/// as typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Cut {
    /// The byte of the line after the slash.
    pub(super) end: usize,
    /// How many of the word's pieces come before that byte.
    pub(super) pieces: usize,
    /// The quote open there.
    pub(super) quote: Quote,
}

/// A word of the line: where it starts (an opening quote included),
/// its parts, and its last slash.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Word {
    pub(super) start: usize,
    pub(super) pieces: Vec<Piece>,
    pub(super) cut: Option<Cut>,
}

impl Word {
    /// The word's value, a variable standing as `$`: enough to know
    /// a command's name or an assignment by.
    fn text(&self) -> String {
        self.pieces
            .iter()
            .map(|piece| match piece.part {
                Part::Char(c) => c,
                Part::Var(_) | Part::NoVar => '$',
            })
            .collect()
    }
}

/// What the cursor is in: the command, and the word being typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Found {
    /// The command the word is an argument of.
    pub(super) command: String,
    /// The words typed after the command and before this one, as
    /// [`Word::text`] reads them: `git checkout` has `checkout`.
    pub(super) args: Vec<String>,
    /// The word being typed; it has no pieces when the cursor is
    /// after a blank.
    pub(super) word: Word,
    /// The quote open at the cursor.
    pub(super) open: Quote,
}

/// Words that run the command after them, each with its options
/// that take a value: they, their options and those values are
/// passed over to find the command.
const WRAPPERS: &[(&str, &[&str])] = &[
    (
        "sudo",
        &["-u", "-g", "-h", "-p", "-C", "-D", "-R", "-T", "-U"],
    ),
    ("time", &["-o", "-f"]),
    ("env", &["-u", "-C", "-S"]),
    ("nohup", &[]),
    ("exec", &[]),
    ("command", &[]),
    ("builtin", &[]),
    ("noglob", &[]),
];

/// Read `before`, the line up to the cursor. `None` when the cursor
/// is not in an argument of a command that can be named: still in
/// the command's own name, or in a command that had a
/// `$(…)` or a backtick pair in it (its words are lost track of
/// until the next command starts).
pub(super) fn at_cursor(before: &str) -> Option<Found> {
    let scan = Scan::of(before);
    if scan.lost {
        return None;
    }
    let (command, args) = command_of(&scan.words)?;
    let word = scan.word.unwrap_or_else(|| Word {
        start: before.len(),
        ..Word::default()
    });
    Some(Found {
        command,
        args,
        word,
        open: scan.quote,
    })
}

/// The quote open at the end of `before`, the line up to the cursor.
/// Known also where [`at_cursor`] names no word: in an assignment
/// (`FILE="`), after a `$(…)` has closed (`echo "$(date)" "`), and
/// before the command's name (`sudo "`).
pub(super) fn quote_at_end(before: &str) -> Quote {
    Scan::of(before).quote
}

/// The command `words` run, and the words after it: the command is
/// the first that is not an assignment (`NAME=value`), a wrapper, an
/// option of a wrapper, or the value of such an option.
fn command_of(words: &[Word]) -> Option<(String, Vec<String>)> {
    // The options of the wrapper last met that take a value.
    let mut with_value: Option<&[&str]> = None;
    let mut words = words.iter().map(Word::text);
    while let Some(text) = words.next() {
        if is_assignment(&text) {
            continue;
        }
        if let Some(takes) = with_value
            && text.starts_with('-')
        {
            if takes.contains(&text.as_str()) {
                // Its value is the next word, whatever that is.
                words.next()?;
            }
            continue;
        }
        match WRAPPERS.iter().find(|(wrapper, _)| *wrapper == text) {
            Some((_, takes)) => with_value = Some(takes),
            None => return Some((text, words.collect())),
        }
    }
    None
}

/// Whether `name` is one a variable can have.
pub(super) fn is_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn is_assignment(text: &str) -> bool {
    text.split_once('=').is_some_and(|(name, _)| is_name(name))
}

type Chars<'a> = std::iter::Peekable<std::str::CharIndices<'a>>;

/// The scan so far.
#[derive(Default)]
struct Scan {
    quote: Quote,
    /// The finished words of the command the scan is in.
    words: Vec<Word>,
    /// The word the scan is in, if it is in one.
    word: Option<Word>,
    /// Each `(` that is open: for a `$(`, the quote it was opened in.
    parens: Vec<Option<Quote>>,
    /// A backtick is open, and the quote it was opened in.
    ticks: Option<Quote>,
    /// A `$(…)` or a backtick pair has closed in this command: which
    /// words are its is no longer known.
    lost: bool,
    /// The last piece pushed was a slash.
    slash_read: bool,
}

impl Scan {
    /// Read the whole of `before`.
    fn of(before: &str) -> Self {
        let mut scan = Self::default();
        let mut chars = before.char_indices().peekable();
        while let Some((at, c)) = chars.next() {
            match scan.quote {
                Quote::Single if c == '\'' => scan.quote = Quote::None,
                Quote::Single => scan.push(at, Part::Char(c)),
                Quote::Double => scan.in_double(at, c, &mut chars),
                Quote::None => scan.unquoted(at, c, &mut chars),
            }
            // A slash was read: the word is cut where the next
            // character starts.
            if std::mem::take(&mut scan.slash_read) {
                let end = match chars.peek() {
                    Some((next_at, _)) => *next_at,
                    None => before.len(),
                };
                scan.cut_at(end);
            }
        }
        scan
    }

    /// A character outside quotes. A `#` is a character like any
    /// other: whether it starts a comment at a prompt differs from
    /// shell to shell, and one written back is escaped.
    fn unquoted(&mut self, at: usize, c: char, chars: &mut Chars<'_>) {
        match c {
            '\\' => self.escaped(at, chars),
            '\'' => self.open(at, Quote::Single),
            '"' => self.open(at, Quote::Double),
            '$' => self.dollar(at, chars),
            '`' => self.tick(),
            '(' => {
                self.parens.push(None);
                self.new_command();
            }
            ')' => self.close_paren(),
            '\n' | ';' | '|' | '&' => self.new_command(),
            '<' | '>' => {
                // `2>&1`: the `&` is the redirection's.
                chars.next_if(|(_, next)| *next == '&');
                self.end_word();
            }
            // Only these end a word (a line break ends the command):
            // any other blank is a character of it, as to a shell.
            ' ' | '\t' => self.end_word(),
            c => self.push(at, Part::Char(c)),
        }
    }

    /// A character inside double quotes.
    fn in_double(&mut self, at: usize, c: char, chars: &mut Chars<'_>) {
        match c {
            '"' => self.quote = Quote::None,
            '\\' => {
                match chars.next_if(|(_, next)| matches!(next, '\\' | '"' | '$' | '`' | '\n')) {
                    Some((_, '\n')) => {}
                    Some((_, next)) => self.push(at, Part::Char(next)),
                    None => self.push(at, Part::Char('\\')),
                }
            }
            '$' => self.dollar(at, chars),
            '`' => self.tick(),
            c => self.push(at, Part::Char(c)),
        }
    }

    /// After an unquoted backslash: the next character is itself. A
    /// backslash before a line break joins the lines; one at the
    /// cursor has nothing to escape yet.
    fn escaped(&mut self, at: usize, chars: &mut Chars<'_>) {
        match chars.next() {
            Some((_, '\n')) => {}
            Some((_, next)) => {
                self.push(at, Part::Char(next));
                if let Some(piece) = self.word.as_mut().and_then(|word| word.pieces.last_mut()) {
                    piece.escaped = true;
                }
            }
            None => self.begin(at),
        }
    }

    /// After a `$`: a variable, a form that is not one, the start of
    /// `$(`, or a `$` that is only itself.
    fn dollar(&mut self, at: usize, chars: &mut Chars<'_>) {
        if chars.next_if(|(_, next)| *next == '(').is_some() {
            self.parens.push(Some(self.quote));
            self.quote = Quote::None;
            self.new_command();
        } else if chars.next_if(|(_, next)| *next == '{').is_some() {
            let mut name = String::new();
            let mut closed = false;
            for (_, inner) in chars.by_ref() {
                closed = inner == '}';
                if closed {
                    break;
                }
                name.push(inner);
            }
            let plain = closed && is_name(&name);
            self.push(at, if plain { Part::Var(name) } else { Part::NoVar });
        } else if chars
            .next_if(|(_, next)| "$?!@*#-0123456789".contains(*next))
            .is_some()
        {
            self.push(at, Part::NoVar);
        } else {
            let mut name = String::new();
            while let Some((_, inner)) =
                chars.next_if(|(_, inner)| inner.is_ascii_alphanumeric() || *inner == '_')
            {
                name.push(inner);
            }
            // With no name after it, a `$` is only itself.
            let part = if name.is_empty() {
                Part::Char('$')
            } else {
                Part::Var(name)
            };
            self.push(at, part);
        }
    }

    /// A backtick: the first opens a command of its own; the second
    /// closes it, back in the quote it was opened in.
    fn tick(&mut self) {
        if let Some(outside) = self.ticks.take() {
            self.quote = outside;
            self.lost = true;
        } else {
            self.ticks = Some(self.quote);
            self.quote = Quote::None;
            self.new_command();
        }
    }

    /// A `)`: the end of a `(…)`, after which a new command starts,
    /// or of a `$(…)`, back in the quote it was opened in.
    fn close_paren(&mut self) {
        match self.parens.pop().flatten() {
            Some(outside) => {
                self.quote = outside;
                self.lost = true;
            }
            None => self.new_command(),
        }
    }

    fn open(&mut self, at: usize, quote: Quote) {
        self.begin(at);
        self.quote = quote;
    }

    /// The scan is in a word from `at` on, if it was not in one.
    fn begin(&mut self, at: usize) {
        self.word.get_or_insert_with(|| Word {
            start: at,
            ..Word::default()
        });
    }

    /// Add `part`, typed at `at`, to the word the scan is in.
    fn push(&mut self, at: usize, part: Part) {
        self.begin(at);
        self.slash_read = part == Part::Char('/');
        let quote = self.quote;
        if let Some(word) = &mut self.word {
            word.pieces.push(Piece {
                quote,
                escaped: false,
                part,
            });
        }
    }

    /// The word the scan is in has its last slash just before `end`.
    const fn cut_at(&mut self, end: usize) {
        let quote = self.quote;
        if let Some(word) = &mut self.word {
            word.cut = Some(Cut {
                end,
                pieces: word.pieces.len(),
                quote,
            });
        }
    }

    fn end_word(&mut self) {
        self.words.extend(self.word.take());
    }

    fn new_command(&mut self) {
        self.word = None;
        self.words.clear();
        self.lost = false;
    }
}
