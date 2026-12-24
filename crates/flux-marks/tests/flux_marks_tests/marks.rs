use std::time::Duration;

use flux_marks::{CommandLine, Nonce, Replied, Reply, ShellMark};

use crate::helpers::{
    NONCE, folder_read, line_back_read, line_read, nonce, read_it, signed, with_folder,
    with_line_back,
};

#[test]
fn a_nonce_is_written_as_its_bytes_in_hex_none_left_out() {
    assert_eq!(nonce().as_text(), NONCE);
    assert_eq!(Nonce::new([0; 16]).as_text(), "0".repeat(32));
}

const fn ended(exit_code: i32) -> ShellMark {
    ShellMark::CommandEnd {
        exit_code,
        ran_for: None,
    }
}

const fn ran(exit_code: i32, ms: u64) -> ShellMark {
    ShellMark::CommandEnd {
        exit_code,
        ran_for: Some(Duration::from_millis(ms)),
    }
}

// The count worked out by hand and not by a helper.
#[test]
fn a_mark_is_read_as_a_script_writes_it() {
    for (payload, mark) in [
        (
            "133;A;flux=00112233445566778899aabbccddeeff;44",
            ShellMark::PromptStart,
        ),
        (
            "133;D;127;flux=00112233445566778899aabbccddeeff;ms=1234;56",
            ran(127, 1234),
        ),
    ] {
        assert_eq!(read_it(payload.as_bytes()), Ok(Some(mark)), "{payload}");
    }
}

#[test]
fn each_kind_of_mark_is_read() {
    let starts = ShellMark::CommandStart;
    for (before, after, mark) in [
        ("A", "", ShellMark::PromptStart),
        ("B", "", ShellMark::PromptEnd),
        ("S", "", ShellMark::LineGoesOn),
        ("C", "", starts(CommandLine::NotSaid)),
        ("C", "line-too-long", starts(CommandLine::TooLong)),
        ("D;0", "", ended(0)),
        ("D;0", "ms=0", ran(0, 0)),
        ("D;130", "ms=1234", ran(130, 1234)),
        // zsh hands on whatever a function returns.
        ("D;1000", "", ended(1000)),
        ("D;-1", "ms=7", ran(-1, 7)),
        ("D;2147483647", "", ended(i32::MAX)),
        ("D;-2147483648", "", ended(i32::MIN)),
        ("D;0", "ms=18446744073709551615", ran(0, u64::MAX)),
    ] {
        assert_eq!(
            read_it(&signed(before, after)),
            Ok(Some(mark)),
            "{before} {after}"
        );
    }
}

#[test]
fn a_line_and_a_folder_are_read() {
    let line = signed("C", "line=git commit -m \"a%3B b\"");
    assert_eq!(line_read(&line), b"git commit -m \"a; b\"");
    let folder = with_folder(b"/Users/me/a%20b/50%25");
    assert_eq!(folder_read(&folder), b"/Users/me/a b/50%");
    assert_eq!(folder_read(&with_folder(b"/")), b"/");
}

#[test]
fn a_reply_is_read_with_the_number_of_what_it_is_to_and_of_the_last_submit() {
    assert_eq!(line_back_read(&with_line_back(b"ls%0Aa%3Bb")), b"ls\na;b");
    for (what, said) in [
        ("line-too-long", Replied::LineTooLong),
        ("taken", Replied::Taken),
        ("cut", Replied::Cut),
        ("not-at-a-prompt", Replied::NotAtAPrompt),
    ] {
        for (number, last, last_said) in [
            (0, None, ""),
            (41, Some(40), "40"),
            (u32::MAX, Some(u32::MAX), "4294967295"),
        ] {
            let reply = Reply {
                to: Some(number),
                last,
                said: said.clone(),
            };
            let sent = signed("R", format!("to={number};last={last_said};{what}"));
            assert_eq!(read_it(&sent), Ok(Some(ShellMark::Reply(reply))));
        }
    }
    let of_what = Reply {
        to: None,
        last: Some(7),
        said: Replied::Cut,
    };
    let sent = signed("R", "to=;last=7;cut");
    assert_eq!(read_it(&sent), Ok(Some(ShellMark::Reply(of_what))));
}

// It is said, and is nothing: not the same as a line not said.
#[test]
fn an_empty_line_is_a_line() {
    assert_eq!(line_read(&signed("C", "line=")), b"");
    assert_eq!(line_back_read(&with_line_back(b"")), b"");
}

#[test]
fn a_line_may_be_any_word_of_the_grammar() {
    for word in [
        "line-too-long",
        "line=",
        "to=1",
        "last=1",
        "taken",
        "ms=0",
        "flux=0",
        "44",
    ] {
        let payload = signed("C", format!("line={word}"));
        assert_eq!(line_read(&payload), word.as_bytes(), "{word}");
        let back = with_line_back(word.as_bytes());
        assert_eq!(line_back_read(&back), word.as_bytes(), "{word}");
    }
}
