use flux_marks::{MarkError, Nonce, read};

use crate::helpers::{EVERY_SHAPE, NONCE, counted, nonce, read_it, signed, signed_by};

#[test]
fn an_osc_that_does_not_say_it_is_fluxs_is_no_mark_and_no_fault() {
    for payload in [
        // Every terminal's marks, as a shell with no key sends them.
        "133;A",
        "133;B",
        "133;C",
        "133;D",
        "133;D;0",
        "133;D;1;aid=42",
        "133;A;k=s;aid=42",
        "133;P;k=i",
        "133;L",
        // fish 4's own, and kitty's.
        "133;A;click_events=1",
        "133;A;special_key=1",
        "133;C;cmdline_url=ls%20-la",
        "133;C;cmdline=ls",
        // iTerm2's, VS Code's, a folder, a title, a link, a color.
        "1337;CurrentDir=/tmp",
        "1337;ShellIntegrationVersion=14;shell=zsh",
        "633;E;ls;00112233445566778899aabbccddeeff",
        "7;file://host/tmp",
        "0;a title",
        "8;;https://example.com",
        "11;?",
        // Next to nothing.
        "",
        ";",
        "133",
        "133;",
        "133;;",
        "133;4",
        // A key that only looks like Flux's.
        "133;A;Flux=00112233445566778899aabbccddeeff;44",
        "133;A;xflux=00112233445566778899aabbccddeeff;44",
        "133;A;flux;44",
        "133;A;cmdline=flux=00112233445566778899aabbccddeeff;44",
    ] {
        assert_eq!(read_it(payload.as_bytes()), Ok(None), "{payload}");
    }
}

#[test]
fn a_signed_payload_on_another_osc_is_no_mark() {
    for number in ["7", "13", "1330", "1337", "633", " 133", "0133"] {
        let payload = counted(format!("{number};A;flux={NONCE}"));
        assert_eq!(read_it(&payload), Ok(None), "{number}");
    }
}

// Each is a good mark but for its signature: its count is right.
#[test]
fn a_signature_holds_only_whole() {
    let upper = NONCE.to_uppercase();
    let longer = format!("{NONCE}0");
    let spaced = format!(" {NONCE}");
    let twice = format!("{NONCE}{NONCE}");
    for signature in [
        "",
        "0",
        NONCE.strip_suffix('f').expect("its last digit"),
        NONCE.strip_prefix('0').expect("its first digit"),
        &longer,
        &spaced,
        &twice,
        &upper,
    ] {
        for (_, before, after) in EVERY_SHAPE {
            assert_eq!(
                read_it(&signed_by(signature, before, after)),
                Err(MarkError::Forged),
                "{signature} {before} {after}"
            );
        }
    }
}

#[test]
fn a_good_mark_with_any_one_digit_of_its_nonce_changed_is_forged() {
    for (_, before, after) in EVERY_SHAPE {
        assert!(matches!(read_it(&signed(before, after)), Ok(Some(_))));
        for place in 0..NONCE.len() {
            let mut other = NONCE.as_bytes().to_vec();
            other[place] = if other[place] == b'7' { b'8' } else { b'7' };
            let other = String::from_utf8(other).expect("hex digits");
            assert_eq!(
                read_it(&signed_by(&other, before, after)),
                Err(MarkError::Forged),
                "{before} {after} at {place}"
            );
        }
    }
}

#[test]
fn one_shells_mark_does_not_hold_for_another() {
    let other = Nonce::new([7; 16]);
    for (_, before, after) in EVERY_SHAPE {
        let payload = signed(before, after);
        assert!(matches!(read(&payload, &nonce()), Ok(Some(_))));
        assert_eq!(read(&payload, &other), Err(MarkError::Forged));
    }
}

// Whatever else is wrong with it: a payload not signed is told no
// more than that.
#[test]
fn a_forged_mark_is_told_only_that_it_is_forged() {
    for payload in [
        "133;C;flux=guess;line=rm -rf /;44",
        "133;C;flux=guess;line=%zz;44",
        "133;D;x;flux=guess;44",
        "133;F;flux=guess;folder=tmp;44",
        "133;C;flux=guess;line=rm",
        "133;Z;flux=guess",
        "133;flux=guess",
        "133;C;line=rm;flux=guess;44",
    ] {
        assert_eq!(
            read_it(payload.as_bytes()),
            Err(MarkError::Forged),
            "{payload}"
        );
    }
}

#[test]
fn a_signature_that_holds_does_not_mend_one_before_it_that_does_not() {
    let payload = counted(format!("133;A;flux=guess;flux={NONCE}"));
    assert_eq!(read_it(&payload), Err(MarkError::Forged));
}
