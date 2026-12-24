use flux_words::{Part, Piece, Role, Token, TokenKind, tokens};

// A piece as a test reads it: `$` for what only the shell can say.
pub(crate) fn said(pieces: &[Piece]) -> String {
    let character = |piece: &Piece| match piece.part {
        Part::Char(character) => character,
        Part::Expansion => '$',
        Part::Command(_) => '`',
    };
    pieces.iter().map(character).collect()
}

pub(crate) fn typed<'line>(line: &'line str, token: &Token) -> &'line str {
    line.get(token.at.clone()).expect("a part of the line")
}

// Each token as it was typed.
pub(crate) fn split(line: &str) -> Vec<&str> {
    tokens(line)
        .iter()
        .map(|token| typed(line, token))
        .collect()
}

// Each word and what it is.
pub(crate) fn roles(line: &str) -> Vec<(&str, Role)> {
    let read = tokens(line);
    let words = read.iter().filter_map(|token| match &token.kind {
        TokenKind::Word(word) => Some((typed(line, token), word.role)),
        _ => None,
    });
    words.collect()
}

// What a shell would hand on as each word.
pub(crate) fn words(line: &str) -> Vec<String> {
    let read = tokens(line);
    let words = read.iter().filter_map(|token| match &token.kind {
        TokenKind::Word(word) => Some(said(&word.pieces)),
        _ => None,
    });
    words.collect()
}

pub(crate) fn numbers(mut seed: u64) -> impl FnMut(usize) -> usize {
    move |below| {
        seed ^= seed << 13_u32;
        seed ^= seed >> 7_u32;
        seed ^= seed << 17_u32;
        usize::try_from(seed % 1_000_003).expect("a small number") % below
    }
}
