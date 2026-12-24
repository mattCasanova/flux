use std::error::Error;

use flux_marks::{Fault, MarkError, MarkKind};

use crate::helpers::{NONCE, broken, counted, nonce, read_it, signed};

#[test]
fn a_line_and_a_folder_are_printed_as_their_kind_and_length_alone() {
    for (before, after, printed) in [
        (
            "C",
            "line=mysql -psecret",
            "Ok(Some(CommandStart(Said(hidden, 14 bytes))))",
        ),
        ("F", "folder=/secret", "Ok(Some(Folder(hidden, 7 bytes)))"),
        (
            "R",
            "to=3;last=;line=mysql -psecret",
            "Ok(Some(Reply(Reply { to: Some(3), last: None, said: Line(hidden, 14 bytes) })))",
        ),
    ] {
        assert_eq!(format!("{:?}", read_it(&signed(before, after))), printed);
    }
}

#[test]
fn a_nonce_is_never_printed() {
    let printed = format!("{:?} {:#?}", nonce(), nonce());
    assert_eq!(printed, "Nonce(hidden) Nonce(hidden)");
    assert!(!printed.contains(NONCE));
}

// Each error as it is printed, and as it and its cause are said, of a
// payload with a secret and the nonce in it.
#[test]
fn no_error_holds_anything_of_its_payload() {
    let unsaid = |why| Err(MarkError::Broken { kind: None, why });
    for (payload, expected) in [
        (counted("133;C;flux=secret"), Err(MarkError::Forged)),
        (
            [signed("C", "line=secret").as_slice(), b"x"].concat(),
            broken(MarkKind::CommandStart, Fault::NotAsSent),
        ),
        (signed("secret", ""), unsaid(Fault::UnknownKind)),
        (
            signed("A", "secret"),
            broken(MarkKind::PromptStart, Fault::WrongParts),
        ),
        (
            signed("D;secret", ""),
            broken(MarkKind::CommandEnd, Fault::NoExitCode),
        ),
        (
            signed("D;0", "ms=secret"),
            broken(MarkKind::CommandEnd, Fault::NoRunTime),
        ),
        (
            signed("C", "line=secret%"),
            broken(MarkKind::CommandStart, Fault::NotEscaped),
        ),
        (
            signed("F", "folder=secret"),
            broken(MarkKind::Folder, Fault::NotFromTheRoot),
        ),
        (
            signed("R", "to=secret;last=secret;line=secret"),
            broken(MarkKind::Reply, Fault::NoNumber),
        ),
    ] {
        let read = read_it(&payload);
        assert_eq!(read, expected);
        let error = read.expect_err("an error");
        let cause = error.source().map(ToString::to_string);
        assert_eq!(cause.is_none(), error == MarkError::Forged);
        let printed = format!("{error:?} {error} {cause:?}");
        assert!(!printed.contains("secret"), "{printed}");
        assert!(!printed.contains(NONCE), "{printed}");
    }
}

#[test]
fn a_broken_mark_says_which_it_was_and_its_cause_says_why() {
    let error = read_it(&signed("D;0", "ms=soon")).expect_err("no run time");
    assert_eq!(
        error.to_string(),
        "the shell's mark of a command's end cannot be read"
    );
    assert_eq!(
        error.source().map(ToString::to_string).as_deref(),
        Some("its run time is no number of milliseconds")
    );
}
