use flux_marks::{Fault, MarkError, MarkKind};

use crate::helpers::{NONCE, broken, counted, read_it, signed};

#[test]
fn parts_that_are_not_the_kinds_own_in_their_order_are_a_fault() {
    use MarkKind::{CommandEnd, CommandStart, Folder, LineGoesOn, PromptEnd, PromptStart, Reply};
    for (kind, before, after) in [
        (PromptStart, "A", "ms=0"),
        (PromptStart, "A", ";"),
        (PromptStart, "A;0", ""),
        (PromptEnd, "B", "line=ls"),
        (PromptEnd, "B;0", ""),
        (CommandStart, "C", "cmdline=ls"),
        (CommandStart, "C", "line-too-long;line=ls"),
        (CommandStart, "C;line=ls", ""),
        // A `;` that was not escaped.
        (CommandStart, "C", "line=ls; ls"),
        (CommandEnd, "D", ""),
        (CommandEnd, "D", "0"),
        (CommandEnd, "D", "ms=5"),
        (CommandEnd, "D;0;ms=5", ""),
        (CommandEnd, "D;0", "line=ls"),
        (CommandEnd, "D;0", "ms=5;ms=5"),
        (Folder, "F", ""),
        (Folder, "F", "line=/tmp"),
        (Folder, "F", "folder=/tmp;folder=/tmp"),
        (Folder, "F;0", "folder=/tmp"),
        (LineGoesOn, "S", "line=ls"),
        (Reply, "R", ""),
        (Reply, "R", "to=1"),
        (Reply, "R", "to=1;last="),
        (Reply, "R", "to=1;last=;last=;taken"),
        (Reply, "R", "to=1;taken"),
        (Reply, "R", "last=;to=1;taken"),
        (Reply, "R", "to=1;to=;taken"),
        (Reply, "R", "taken"),
        (Reply, "R", "taken;to=1;last="),
        (Reply, "R", "to=1;last=;folder=/tmp"),
        (Reply, "R", "to=1;last=;taken;taken"),
        (Reply, "R", "to=1;last=;taken so"),
        (Reply, "R", "to=1;last=;line=ls; ls"),
        (Reply, "R;1", "to=1;last=;line=ls"),
    ] {
        assert_eq!(
            read_it(&signed(before, after)),
            broken(kind, Fault::WrongParts),
            "{before} {after}"
        );
    }
}

#[test]
fn a_mark_signed_twice_is_a_fault() {
    let payload = counted(format!("133;A;flux={NONCE};flux={NONCE}"));
    assert_eq!(
        read_it(&payload),
        broken(MarkKind::PromptStart, Fault::WrongParts)
    );
}

#[test]
fn a_signed_kind_flux_has_not_is_a_fault_and_says_no_kind() {
    let unknown = Err(MarkError::Broken {
        kind: None,
        why: Fault::UnknownKind,
    });
    for kind in ["", "a", "AA", "E", "P", "0", " A"] {
        assert_eq!(read_it(&signed(kind, "")), unknown, "{kind}");
    }
    let none = counted(format!("133;flux={NONCE};A"));
    assert_eq!(read_it(&none), unknown);
}

// The kind is said, so the command can still be ended.
#[test]
fn an_exit_code_or_a_run_time_that_is_no_number_is_a_fault() {
    for code in [
        "",
        "x",
        "+1",
        " 1",
        "1 ",
        "1.0",
        "0x1",
        "--1",
        "2147483648",
        "\u{661}",
        "exit=1",
    ] {
        assert_eq!(
            read_it(&signed(&format!("D;{code}"), "ms=5")),
            broken(MarkKind::CommandEnd, Fault::NoExitCode),
            "{code}"
        );
    }
    for time in [
        "",
        "x",
        "+1",
        "-1",
        " 1",
        "1.5",
        "1e3",
        "18446744073709551616",
    ] {
        assert_eq!(
            read_it(&signed("D;0", format!("ms={time}"))),
            broken(MarkKind::CommandEnd, Fault::NoRunTime),
            "{time}"
        );
    }
    assert_eq!(
        read_it(&signed("D;0", b"ms=\xff")),
        broken(MarkKind::CommandEnd, Fault::NoRunTime)
    );
}

// Only one cut short may have none.
#[test]
fn a_reply_to_no_number_is_a_fault() {
    for number in ["", "x", "+1", "-1", " 1", "1.0", "4294967296"] {
        for said in [
            "line=ls",
            "line-too-long",
            "taken",
            "cut",
            "not-at-a-prompt",
        ] {
            if (number, said) != ("", "cut") {
                assert_eq!(
                    read_it(&signed("R", format!("to={number};last=;{said}"))),
                    broken(MarkKind::Reply, Fault::NoNumber),
                    "{number} {said}"
                );
            }
        }
    }
}

#[test]
fn a_last_submit_that_is_no_number_is_a_fault() {
    for number in ["x", "+1", "-1", " 1", "1.0", "4294967296"] {
        for (to, said) in [("1", "taken"), ("1", "line="), ("", "cut")] {
            assert_eq!(
                read_it(&signed("R", format!("to={to};last={number};{said}"))),
                broken(MarkKind::Reply, Fault::NoNumber),
                "{number} {said}"
            );
        }
    }
}

#[test]
fn a_folder_not_named_from_the_root_is_a_fault() {
    for folder in ["", ".", "tmp", "~/src", " /tmp"] {
        assert_eq!(
            read_it(&signed("F", format!("folder={folder}"))),
            broken(MarkKind::Folder, Fault::NotFromTheRoot),
            "{folder}"
        );
    }
}
