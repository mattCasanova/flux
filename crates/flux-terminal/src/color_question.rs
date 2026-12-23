use std::str;

use flux_color::Color;
use flux_palette::Palette;
use flux_screenbuffer::{OSC_BETWEEN_PARTS, OscEnd};

use crate::constants::{BACKGROUND, BELL, CURSOR, FOREGROUND, NUMBERED, OSC, QUESTION, ST};

// A color a program asked for, read from its OSC: which one, and
// nothing else of what the program wrote. An answer is made of this
// and of the palette alone, so no byte of a question can come back
// to the program that sent it, where a shell would read it as
// typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ColorAsked {
    Named(Named),
    Numbered(u8),
}

// The answer to one question about a color: bytes for the program
// that asked. Its text is private, so only this file makes one, and
// it makes one of a `ColorAsked` and the palette: an answer holds
// no byte a program wrote.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Answer(String);

impl Answer {
    pub(crate) fn into_bytes(self) -> Vec<u8> {
        self.0.into_bytes()
    }
}

// The three colors a terminal has besides the 256, in xterm's
// order: an OSC that names one may go on to those after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Named {
    Foreground,
    Background,
    Cursor,
}

// Why a part of an OSC that names a color is answered nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unanswered {
    // In the place of a color there is no `?`: a color to set, or
    // nothing a color can be read from.
    NoQuestion,
    // What should number one of the 256 is no number from 0 to 255.
    NoNumber,
    // The numbers and what is asked of each do not come in pairs.
    NotInPairs,
    // A part past the cursor's color: xterm's next colors (the
    // pointer's, a selection's) are ones Flux has none of.
    PastTheCursor,
}

impl Named {
    const ALL: [Self; 3] = [Self::Foreground, Self::Background, Self::Cursor];

    const fn code(self) -> &'static str {
        match self {
            Self::Foreground => FOREGROUND,
            Self::Background => BACKGROUND,
            Self::Cursor => CURSOR,
        }
    }

    const fn next(self) -> Option<Self> {
        match self {
            Self::Foreground => Some(Self::Background),
            Self::Background => Some(Self::Cursor),
            Self::Cursor => None,
        }
    }

    const fn of(self, palette: &Palette) -> Color {
        match self {
            Self::Foreground => palette.foreground(),
            Self::Background => palette.background(),
            Self::Cursor => palette.cursor(),
        }
    }
}

// What a program is answered for an OSC, and all this file gives:
// an answer for each color the OSC asks, in the order asked, made
// of the palette and ended as the OSC was. An OSC that names no
// color is answered nothing, and so is a part of one that asks
// nothing, which is said by its kind alone: an OSC holds what a
// program wrote.
pub(crate) fn answers(payload: &[u8], ended: OscEnd, palette: &Palette) -> Vec<Answer> {
    asked(payload)
        .into_iter()
        .filter_map(|part| match part {
            Ok(color) => Some(answer(color, palette, ended)),
            Err(why) => {
                log::debug!("a part of an OSC that names a color is answered nothing: {why:?}");
                None
            }
        })
        .collect()
}

// Which color an OSC is of, by its first part.
#[derive(Clone, Copy)]
enum Names {
    OneOfThe256,
    From(Named),
}

impl Names {
    fn of(code: &[u8]) -> Option<Self> {
        if code == NUMBERED.as_bytes() {
            return Some(Self::OneOfThe256);
        }
        Named::ALL
            .into_iter()
            .find(|named| code == named.code().as_bytes())
            .map(Self::From)
    }
}

// What an OSC asks of the colors, a part at a time and in the order
// written: each color asked for, or why a part is answered nothing.
// An OSC that names no color gives nothing at all, and is read no
// further than its first part: a title, a link or a copy may be
// megabytes, and is none of this file's to take apart. Each rule
// is the library's own (`vte/src/ansi.rs`, where it reads OSC 4 and
// OSC 10 to 12, as xterm does), so what is answered here is what
// the library would have its holder answer.
fn asked(payload: &[u8]) -> Vec<Result<ColorAsked, Unanswered>> {
    let mut halves = payload.splitn(2, |byte| *byte == OSC_BETWEEN_PARTS);
    let Some(names) = halves.next().and_then(Names::of) else {
        return Vec::new();
    };
    let parts: Vec<&[u8]> = halves.next().map_or_else(Vec::new, |rest| {
        rest.split(|byte| *byte == OSC_BETWEEN_PARTS).collect()
    });
    match names {
        Names::OneOfThe256 => numbered(&parts),
        Names::From(first) => named(first, &parts),
    }
}

// `4 ; number ; ? ; number ; ?`: each pair is read by itself, so one
// that sets a color, or names no number, costs the others nothing.
// Seven pairs is the most one OSC holds: the parser keeps 16 parts
// of an OSC, and one that comes with 16 or more is told as not
// whole and never as an OSC, so one read here has 15 at most, the
// `4` and seven pairs. xterm answers as many as are asked.
fn numbered(parts: &[&[u8]]) -> Vec<Result<ColorAsked, Unanswered>> {
    let (pairs, odd) = parts.as_chunks::<2>();
    if pairs.is_empty() || !odd.is_empty() {
        return vec![Err(Unanswered::NotInPairs)];
    }
    pairs
        .iter()
        .map(|[number, what]| {
            let number = number_of(number).ok_or(Unanswered::NoNumber)?;
            if *what == QUESTION {
                Ok(ColorAsked::Numbered(number))
            } else {
                Err(Unanswered::NoQuestion)
            }
        })
        .collect()
}

// `10 ; ?` asks the foreground, and a part after it is of the next
// color in xterm's order: `10 ; ? ; ?` asks the background too, and
// `11 ; ? ; ?` the background and the cursor.
fn named(first: Named, parts: &[&[u8]]) -> Vec<Result<ColorAsked, Unanswered>> {
    if parts.is_empty() {
        return vec![Err(Unanswered::NoQuestion)];
    }
    let mut read = Vec::new();
    let mut color = Some(first);
    for part in parts {
        let Some(named) = color else {
            read.push(Err(Unanswered::PastTheCursor));
            break;
        };
        read.push(if *part == QUESTION {
            Ok(ColorAsked::Named(named))
        } else {
            Err(Unanswered::NoQuestion)
        });
        color = named.next();
    }
    read
}

// Digits and nothing else, as the library reads a number: a sign is
// no part of one, and a number past 255 is none of the 256.
fn number_of(part: &[u8]) -> Option<u8> {
    if part.is_empty() || !part.iter().all(u8::is_ascii_digit) {
        return None;
    }
    str::from_utf8(part).ok()?.parse().ok()
}

// The answer to one question, in xterm's form: the OSC of the
// question with the color in the place of its `?`, each channel as
// four hex digits, and ended as the question was. A channel is a
// byte, said twice: ff is ffff and 80 is 8080, as xterm and the
// library say a byte in sixteen bits. The number is the one read
// and not the digits written, so `4 ; 007 ; ?` is answered as 7.
fn answer(asked: ColorAsked, palette: &Palette, ended: OscEnd) -> Answer {
    let (code, color) = match asked {
        ColorAsked::Named(named) => (named.code().to_owned(), named.of(palette)),
        ColorAsked::Numbered(number) => (format!("{NUMBERED};{number}"), palette.indexed(number)),
    };
    let [r, g, b] = color.to_rgb();
    let end = match ended {
        OscEnd::Bell => BELL,
        OscEnd::St => ST,
    };
    Answer(format!(
        "{OSC}{code};rgb:{r:02x}{r:02x}/{g:02x}{g:02x}/{b:02x}{b:02x}{end}"
    ))
}
