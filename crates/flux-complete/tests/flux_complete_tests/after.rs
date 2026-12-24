// Whatever is put in, all that follows it is read as it was.

use flux_complete::{Candidate, Edit, Kind, Unoffered, asked};
use flux_words::{Part, Role, TokenKind, tokens};

use crate::helpers::{answer, around, found, numbers, one};

#[derive(Debug, PartialEq, Eq)]
enum Read {
    // The word that is typed in begins before, so only its end is known.
    Token(usize, Option<Role>, String),
    Piece(usize, usize, String),
}

// Of every token and piece at every depth, those after a place of the line,
// told by how far from its end they are.
fn read_after(line: &str, place: usize) -> Vec<Read> {
    let mut all = Vec::new();
    let mut lines = vec![(0, line)];
    while let Some((starts, inner)) = lines.pop() {
        for token in tokens(inner) {
            let from_the_end = |at: usize| line.len() - (starts + at);
            let is_after = |at: usize| starts + at >= place;
            let (role, pieces) = match token.kind {
                TokenKind::Word(word) => (Some(word.role), word.pieces),
                TokenKind::Joins
                | TokenKind::LineEnd
                | TokenKind::Opens
                | TokenKind::Closes
                | TokenKind::Redirects
                | TokenKind::Comment
                | TokenKind::HereText => (None, Vec::new()),
            };
            // Lines joined at a word's end are in it, and say nothing.
            let left = line.get(place..starts + token.at.end);
            if left.is_some_and(|left| !left.replace("\\\n", "").is_empty()) {
                let kind = if role.is_some() { "word" } else { "sign" };
                all.push(Read::Token(
                    from_the_end(token.at.end),
                    role,
                    kind.to_owned(),
                ));
            }
            for piece in pieces {
                if is_after(piece.at.start) {
                    let part = match &piece.part {
                        Part::Char(character) => character.to_string(),
                        Part::Expansion => "expansion".to_owned(),
                        Part::Command(_) => "command".to_owned(),
                    };
                    all.push(Read::Piece(
                        from_the_end(piece.at.start),
                        from_the_end(piece.at.end),
                        format!("{part} {:?} {}", piece.quote, piece.is_escaped),
                    ));
                }
                if let Part::Command(inside) = piece.part {
                    let command = inner.get(inside.clone()).expect("a part of the line");
                    lines.push((starts + inside.start, command));
                }
            }
        }
    }
    all
}

fn names() -> Vec<Candidate> {
    let mut names = found(&[
        "f",
        "fo/",
        "foo",
        "f o'",
        "2",
        "21/",
        "o\"$(x)`x`",
        "#f",
        "~f",
        "+f",
        "-2/",
        "=o",
        "f;x&",
    ]);
    names.push(one("f\\!x", Kind::File));
    names
}

#[test]
fn what_follows_is_read_as_it_was_for_every_caret_of_whatever_is_typed() {
    const PARTS: [&str; 34] = [
        " ", " ", " ", "f", "o", "2", "'", "'", "\"", "\"", "\\", "$", "$(", "(", ")", "`", "{",
        "}", "<", ">", "&", "|", ";", "\n", "#", "=", "<<", "~", "/", "/", "..", "!", "\\\n", "$'",
    ];
    let mut next = numbers(0x9e37_79b9_7f4a_7c15);
    let names = names();
    let (mut edits, mut refused) = (0_usize, 0_usize);
    for _ in 0..10_000_u32 {
        let count = next(10);
        let typed: String = (0..count).map(|_| PARTS[next(PARTS.len())]).collect();
        let line = format!("ls {typed}");
        for caret in (0..=line.len()).filter(|&at| line.is_char_boundary(at)) {
            let asked = match asked(&line, caret, &around()) {
                Ok(asked) => asked,
                Err(why) => {
                    refused += usize::from(why == Unoffered::NotSure);
                    continue;
                }
            };
            let answer = answer(&asked, &names);
            let fits = asked.fits(&answer).expect("it was found for this");
            let each = fits.those.iter().map(|one| asked.takes(one));
            let all: Vec<Edit> = asked.slash().map_or_else(
                || each.chain(asked.at_once(&fits)).collect(),
                |slash| vec![slash],
            );
            for edit in all {
                let was = read_after(&line, edit.over.end);
                let mut after = line.clone();
                after.replace_range(edit.over.clone(), &edit.text);
                let is = read_after(&after, edit.over.start + edit.text.len());
                assert_eq!(is, was, "{line:?} at {caret} became {after:?}");
                edits += 1;
            }
        }
    }
    assert!(edits > 30_000 && refused > 15_000, "{edits}, {refused}");
}
