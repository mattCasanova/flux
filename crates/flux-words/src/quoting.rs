use crate::constants::{ACCENTS, PLAIN_SIGNS};
use crate::token::Quote;

// The quotes round a name written into a line: the one open where it
// starts, the one it is written in, and the one what follows it is to be
// read in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Quotes {
    pub before: Quote,
    pub within: Quote,
    pub after: Quote,
}

// Whether a line can hold a name. One with a control character in it cannot:
// each is a key to a shell or a program, and would act where it was meant to
// be read.
#[must_use]
pub fn is_writable(name: &str) -> bool {
    !name.is_empty() && !name.chars().any(char::is_control)
}

// A name so written that zsh, bash and fish all read it back as that name
// and nothing else (in `$'…'`, zsh and bash).
#[must_use]
pub fn written(name: &str, quotes: Quotes) -> String {
    let mut text = String::new();
    turn(&mut text, quotes.before, quotes.within);
    for character in name.chars() {
        write(&mut text, character, quotes.within);
    }
    turn(&mut text, quotes.within, quotes.after);
    text
}

fn turn(text: &mut String, from: Quote, to: Quote) {
    if from != to {
        text.push_str(from.closes());
        text.push_str(to.opens());
    }
}

impl Quote {
    #[must_use]
    pub const fn closes(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Single | Self::Dollar => "'",
            Self::Double => "\"",
        }
    }

    const fn opens(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Single => "'",
            Self::Double => "\"",
            Self::Dollar => "$'",
        }
    }
}

fn write(text: &mut String, character: char, within: Quote) {
    let is_escaped = match within {
        // What a shell does with the rest (blanks, quotes, `$`, `;`, `*`,
        // `~`, `!`, `#`) differs, and a backslash before any of them means
        // the character itself in all of them. Letters and digits never
        // have one: `\n` and the like are escapes in fish.
        Quote::None => !is_plain(character),
        // These are written outside their quotes. In double ones zsh and
        // bash, at a prompt, read `!` as history, and bash keeps a backslash
        // put before it, as fish does one before a backtick. In single ones
        // nothing escapes the quote's own mark, and fish alone reads a
        // backslash as more than itself.
        Quote::Double if matches!(character, '!' | '`') => return outside(text, character, within),
        Quote::Dollar if character == '!' => return outside(text, character, within),
        Quote::Single if matches!(character, '\'' | '\\') => {
            return outside(text, character, within);
        }
        Quote::Double => matches!(character, '\\' | '"' | '$'),
        Quote::Dollar => matches!(character, '\\' | '\''),
        Quote::Single => false,
    };
    if is_escaped {
        text.push('\\');
    }
    text.push(character);
}

fn outside(text: &mut String, character: char, within: Quote) {
    turn(text, within, Quote::None);
    text.push('\\');
    text.push(character);
    turn(text, Quote::None, within);
}

fn is_plain(character: char) -> bool {
    character.is_ascii_alphanumeric()
        || PLAIN_SIGNS.contains(&character)
        || (!character.is_ascii() && character.is_alphabetic())
        || ACCENTS.iter().any(|accents| accents.contains(&character))
}
