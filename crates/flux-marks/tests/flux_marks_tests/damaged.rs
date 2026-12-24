use flux_marks::{Fault, MarkError, MarkKind};

use crate::helpers::{EVERY_SHAPE, NONCE, broken, read_it, signed, with_line};

// What a job in the background, or a key echoed, prints. Some would
// make a mark of the same shape, with another code or another line.
const PRINTED: [&str; 14] = [
    "0",
    "1",
    "44",
    "x",
    " ",
    ";",
    "0;",
    ";0",
    "%41",
    "ms=1;",
    "A;",
    "D;0;",
    ";line=ls",
    "[1]  + done  make",
];

// The parser hands it on as part of the mark. Outside the signature
// the mark is broken; inside it, it is forged or no mark at all.
#[test]
fn a_mark_with_anything_printed_into_it_anywhere_is_never_read() {
    for (_, before, after) in EVERY_SHAPE {
        let whole = signed(before, after);
        let kind = "133;".len();
        let signature = kind + before.len() + ";".len();
        let signed_to = signature + "flux=".len() + NONCE.len();
        for printed in PRINTED {
            for place in 0..=whole.len() {
                let (start, rest) = whole.split_at(place);
                let read = read_it(&[start, printed.as_bytes(), rest].concat());
                let covered = (kind..signature).contains(&place) || place > signed_to;
                let expected = if covered {
                    matches!(
                        read,
                        Err(MarkError::Broken {
                            why: Fault::NotAsSent,
                            ..
                        })
                    )
                } else {
                    !matches!(read, Ok(Some(_)))
                };
                assert!(
                    expected,
                    "{printed:?} in {before} {after} at {place}: {read:?}"
                );
            }
        }
    }
}

// Past its kind's letter, damage leaves the kind to be told.
#[test]
fn a_mark_damaged_after_its_signature_still_says_its_kind() {
    for (kind, before, after) in EVERY_SHAPE {
        let mut whole = signed(before, after);
        let signed_to = format!("133;{before};flux={NONCE};").len();
        whole.insert(signed_to, b'x');
        assert_eq!(
            read_it(&whole),
            broken(kind, Fault::NotAsSent),
            "{before} {after}"
        );
    }
}

// A cut is told by the parser as if the mark were whole, wherever it
// falls. Before the signature's key it is as any shell's mark.
#[test]
fn a_mark_cut_anywhere_is_never_read() {
    for (kind, before, after) in EVERY_SHAPE {
        let whole = signed(before, after);
        let key = format!("133;{before};flux=").len();
        let signature = key + NONCE.len();
        for cut in 0..whole.len() {
            let expected = if cut < key {
                Ok(None)
            } else if cut < signature {
                Err(MarkError::Forged)
            } else {
                broken(kind, Fault::NotAsSent)
            };
            assert_eq!(
                read_it(&whole[..cut]),
                expected,
                "{before} {after} at {cut}"
            );
        }
    }
}

#[test]
fn a_mark_with_any_byte_of_it_dropped_is_never_read() {
    for (_, before, after) in EVERY_SHAPE {
        for place in 0..signed(before, after).len() {
            let mut payload = signed(before, after);
            payload.remove(place);
            assert!(
                !matches!(read_it(&payload), Ok(Some(_))),
                "{before} {after} at {place}"
            );
        }
    }
}

// The parser drops a control character with no word, so a script
// that forgot to escape one counted a byte that never came.
#[test]
fn a_line_whose_control_characters_the_parser_dropped_is_a_fault() {
    let mut payload = with_line(b"printf 'a\tb'");
    payload.retain(|byte| *byte != b'\t');
    assert_eq!(
        read_it(&payload),
        broken(MarkKind::CommandStart, Fault::NotAsSent)
    );
}

#[test]
fn a_count_is_the_one_number_written_the_one_way() {
    let so_far = format!("133;A;flux={NONCE};");
    assert_eq!(so_far.len(), 44);
    for count in [
        "", "0", "43", "45", "044", "+44", " 44", "44 ", "440", "4", "44;", "end",
    ] {
        assert_eq!(
            read_it(format!("{so_far}{count}").as_bytes()),
            broken(MarkKind::PromptStart, Fault::NotAsSent),
            "{count}"
        );
    }
}
