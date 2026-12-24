use std::array;

use flux_marks::{MarkError, Nonce};

use crate::helpers::{
    Dice, Escapes, escaped, folder_read, line_read, read_it, signed, signed_by, with_folder,
    with_line,
};

const SEED: u64 = 0x0b1a_5eed;
const RUNS: usize = 5_000;
const LONGEST: usize = 200;

// Bytes with the grammar's own words among them, so what is sent
// looks like a mark's end or a part of one as often as not.
fn anything(dice: &mut Dice) -> Vec<u8> {
    let words: [&[u8]; 8] = [
        b";44",
        b"%3B",
        b";line=",
        b";flux=",
        b"\x1b\\",
        b"\x07",
        b"%",
        "\u{e9}\u{6f22}".as_bytes(),
    ];
    let mut bytes = Vec::new();
    for _ in 0..dice.roll(LONGEST) {
        if dice.roll(8) == 0 {
            bytes.extend_from_slice(words[dice.roll(words.len())]);
        } else {
            bytes.push(u8::try_from(dice.roll(256)).expect("under 256"));
        }
    }
    bytes
}

// Both ways of escaping in one, as a shell may escape more than it
// must.
fn sent(bytes: &[u8], dice: &mut Dice) -> Vec<u8> {
    bytes
        .iter()
        .flat_map(|byte| {
            let escapes = [Escapes::WhatItMust, Escapes::AllButAUrls][dice.roll(2)];
            escaped(&[*byte], escapes)
        })
        .collect()
}

#[test]
fn whatever_the_line_and_the_folder_they_are_read_as_they_were() {
    let mut dice = Dice::new(SEED);
    for run in 0..RUNS {
        let line = anything(&mut dice);
        let line_sent = with_line(&sent(&line, &mut dice));
        assert_eq!(line_read(&line_sent), line, "run {run}");
        let folder = [b"/", anything(&mut dice).as_slice()].concat();
        let folder_sent = with_folder(&sent(&folder, &mut dice));
        assert_eq!(folder_read(&folder_sent), folder, "run {run}");
    }
}

fn any_nonce(dice: &mut Dice) -> Nonce {
    Nonce::new(array::from_fn(|_| {
        u8::try_from(dice.roll(256)).expect("under 256")
    }))
}

// Whatever is said, by a shell that signs with anything but this
// pane's nonce.
#[test]
fn no_good_mark_with_another_nonce_is_read() {
    let mut dice = Dice::new(SEED);
    for run in 0..RUNS {
        let line = [b"line=", sent(&anything(&mut dice), &mut dice).as_slice()].concat();
        assert!(matches!(read_it(&signed("C", &line)), Ok(Some(_))));
        let other = any_nonce(&mut dice);
        assert_eq!(
            read_it(&signed_by(other.as_text(), "C", &line)),
            Err(MarkError::Forged),
            "run {run}"
        );
    }
}
