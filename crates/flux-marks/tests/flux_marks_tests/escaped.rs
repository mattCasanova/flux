use flux_marks::{CommandLine, Fault, MarkKind, ShellMark};

use crate::helpers::{
    Escapes, MOST_BYTES, broken, escaped, folder_read, line_back_read, line_read, read_it,
    with_folder, with_line, with_line_back,
};

#[test]
fn every_byte_there_is_goes_through_a_line_and_a_folder() {
    for byte in 0..=u8::MAX {
        let (line, folder) = ([b'a', byte, b'z'], [b'/', byte, b'z']);
        for escapes in [Escapes::WhatItMust, Escapes::AllButAUrls] {
            let line_sent = with_line(&escaped(&line, escapes));
            assert_eq!(line_read(&line_sent), line, "{byte} {escapes:?}");
            let back_sent = with_line_back(&escaped(&line, escapes));
            assert_eq!(line_back_read(&back_sent), line, "{byte} {escapes:?}");
            let folder_sent = with_folder(&escaped(&folder, escapes));
            assert_eq!(folder_read(&folder_sent), folder, "{byte} {escapes:?}");
        }
    }
}

#[test]
fn every_byte_is_read_from_its_hex_in_either_case() {
    for byte in 0..=u8::MAX {
        for hex in [format!("%{byte:02x}"), format!("%{byte:02X}")] {
            assert_eq!(line_read(&with_line(hex.as_bytes())), [byte], "{hex}");
        }
    }
}

#[test]
fn a_byte_that_should_have_been_escaped_and_was_not_is_a_fault() {
    for byte in (0..b' ').chain(0x7f..=u8::MAX) {
        let bare = [b'/', byte];
        assert_eq!(
            read_it(&with_line(&bare)),
            broken(MarkKind::CommandStart, Fault::NotEscaped),
            "{byte}"
        );
        assert_eq!(
            read_it(&with_line_back(&bare)),
            broken(MarkKind::Reply, Fault::NotEscaped),
            "{byte}"
        );
        assert_eq!(
            read_it(&with_folder(&bare)),
            broken(MarkKind::Folder, Fault::NotEscaped),
            "{byte}"
        );
    }
}

#[test]
fn an_escape_that_is_not_two_hex_digits_is_a_fault() {
    for bad in ["%", "%4", "%4g", "%g4", "%%41", "% 41", "%+1", "a%"] {
        let bad = format!("/{bad}");
        let (line, folder) = (with_line(bad.as_bytes()), with_folder(bad.as_bytes()));
        assert_eq!(
            read_it(&line),
            broken(MarkKind::CommandStart, Fault::NotEscaped),
            "{bad}"
        );
        assert_eq!(
            read_it(&folder),
            broken(MarkKind::Folder, Fault::NotEscaped),
            "{bad}"
        );
    }
}

// The bound is on the bytes the shell read, however many were sent
// for them. The command still started, so the mark still holds.
#[test]
fn a_line_is_too_long_one_byte_past_the_bound_and_its_command_still_starts() {
    for one in ["x", "%C3"] {
        let sent = |count| with_line(one.repeat(count).as_bytes());
        assert_eq!(line_read(&sent(MOST_BYTES)).len(), MOST_BYTES, "{one}");
        assert_eq!(
            read_it(&sent(MOST_BYTES + 1)),
            Ok(Some(ShellMark::CommandStart(CommandLine::TooLong))),
            "{one}"
        );
    }
}

// Its shell's line is empty by then, so it is not taken to lie there.
#[test]
fn a_line_handed_back_past_the_bound_with_no_word_of_it_is_a_fault() {
    let sent = |count| with_line_back(b"x".repeat(count).as_slice());
    assert_eq!(line_back_read(&sent(MOST_BYTES)).len(), MOST_BYTES);
    assert_eq!(
        read_it(&sent(MOST_BYTES + 1)),
        broken(MarkKind::Reply, Fault::LineTooLong)
    );
}

#[test]
fn a_folder_past_the_bound_is_a_fault() {
    let sent = |count| with_folder("/".repeat(count).as_bytes());
    assert_eq!(folder_read(&sent(MOST_BYTES)).len(), MOST_BYTES);
    assert_eq!(
        read_it(&sent(MOST_BYTES + 1)),
        broken(MarkKind::Folder, Fault::FolderTooLong)
    );
}
