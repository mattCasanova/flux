//! Tests for the status protocol: what is heard, kept, capped and
//! refused.

use super::report::base64;
use super::*;

fn heard(reports: &[&str]) -> Records {
    let mut records = Records::default();
    for report in reports {
        records.hear(report.as_bytes());
    }
    records
}

#[test]
fn the_question_is_known_and_changes_nothing() {
    let mut records = Records::default();
    assert_eq!(records.hear(b"?"), Heard::Question);
    assert_eq!(records.summary(), None);
    // What Claude Code sends once answered.
    assert_eq!(records.hear(b"state=idle:app=claude-code"), Heard::Report);
    let summary = records.summary().unwrap();
    assert_eq!(summary.state, State::Idle);
    assert_eq!(summary.app.as_deref(), Some("claude-code"));
}

#[test]
fn a_report_replaces_its_record_whole() {
    // "Allow?" and "Flux" in base64.
    let mut records = heard(&["state=blocked:kind=permission:msg=QWxsb3c/:title=Rmx1eA=="]);
    let summary = records.summary().unwrap();
    assert_eq!(summary.state, State::Blocked);
    assert_eq!(summary.kind, Some(Kind::Permission));
    assert_eq!(summary.msg.as_deref(), Some("Allow?"));
    assert_eq!(summary.title.as_deref(), Some("Flux"));

    records.hear(b"state=working:kind=question:progress=40");
    let summary = records.summary().unwrap();
    assert_eq!(summary.state, State::Working);
    assert_eq!(summary.kind, None, "a kind means nothing unless blocked");
    assert_eq!(summary.progress, Some(40));
    assert_eq!(summary.msg, None, "a key not sent is gone");
    assert_eq!(summary.title, None);

    records.hear(b"state=done:progress=40");
    assert_eq!(records.summary().unwrap().progress, None);
}

#[test]
fn spaces_bad_pairs_and_unknown_keys_are_passed_over() {
    let records = heard(&[" state = working : nonsense : KEY=1 : later=x : progress=abc "]);
    let summary = records.summary().unwrap();
    assert_eq!(summary.state, State::Working);
    assert_eq!(summary.progress, None);
    // The last of a repeated key wins.
    let records = heard(&["state=idle:state=blocked:kind=nope"]);
    assert_eq!(records.summary().unwrap().state, State::Blocked);
    assert_eq!(records.summary().unwrap().kind, None);
}

#[test]
fn what_cannot_be_used_changes_nothing() {
    let mut records = heard(&["state=working"]);
    for bad in [
        "",
        "kind=question",
        "state=thinking",
        "state=done:id=a//b",
        "state=done:id=a b",
        "state=done:title=Q",
        // A newline, and an escape, in the text.
        "state=done:msg=YQpi",
        "state=done:msg=G1szMW0=",
        // Not UTF-8.
        "state=done:msg=//8=",
    ] {
        assert_eq!(records.hear(bad.as_bytes()), Heard::Nothing, "{bad:?}");
    }
    assert_eq!(records.summary().unwrap().state, State::Working);
    assert_eq!(records.len(), 1);

    let long = format!("state=done:msg={}", "QUFB".repeat(700));
    assert_eq!(records.hear(long.as_bytes()), Heard::Nothing);
    let huge = format!("state=done:x={}", "a".repeat(5000));
    assert_eq!(records.hear(huge.as_bytes()), Heard::Nothing);
    let deep = "state=done:id=a/b/c/d/e/f/g/h/i";
    assert_eq!(records.hear(deep.as_bytes()), Heard::Nothing);
}

#[test]
fn text_that_reorders_or_hides_is_disarmed() {
    // "a", a right-to-left override, "b", a zero-width space, "c".
    let records = heard(&["state=blocked:msg=YeKArmLigItj"]);
    assert_eq!(records.summary().unwrap().msg.as_deref(), Some("abc"));
}

#[test]
fn the_most_pressing_record_speaks_for_the_pane() {
    let mut records = heard(&[
        "state=working:app=claude-code:title=Rmx1eA==",
        "state=working:id=agents/1",
        "state=done:id=agents/2",
        "state=blocked:id=agents/3:kind=question",
    ]);
    let summary = records.summary().unwrap();
    assert_eq!(summary.state, State::Blocked);
    assert_eq!(summary.kind, Some(Kind::Question));
    assert_eq!(summary.title.as_deref(), Some("Flux"), "the program's own");
    assert_eq!(summary.app.as_deref(), Some("claude-code"));
    assert_eq!((summary.busy_under, summary.under), (2, 3));

    // Clearing a record takes what is under it too.
    assert_eq!(records.hear(b"state=clear:id=agents"), Heard::Report);
    let summary = records.summary().unwrap();
    assert_eq!((summary.state, summary.under), (State::Working, 0));
    assert_eq!(records.hear(b"state=clear:id=agents"), Heard::Nothing);
    assert_eq!(records.hear(b"state=clear"), Heard::Report);
    assert_eq!(records.summary(), None);
}

#[test]
fn ties_go_to_the_programs_own_record_and_clear_is_exact() {
    // All working: the summary's words are the program's own.
    let mut records = heard(&[
        "state=working:id=ab:progress=10",
        "state=working:progress=70",
        "state=working:id=a:progress=20",
    ]);
    assert_eq!(records.summary().unwrap().progress, Some(70));
    // `a` is not `ab`.
    records.hear(b"state=clear:id=a");
    assert_eq!(records.len(), 2);
    assert!(records.by_id.contains_key("ab"));
}

#[test]
fn limits_are_on_the_encoded_text_and_on_keys() {
    assert_eq!(
        Records::default().hear(b"state=done:title=Rmx1eA=="),
        Heard::Report
    );
    // 260 encoded bytes, 195 decoded: over both of a title's limits.
    let long = format!("state=done:title={}", "QUFB".repeat(65));
    assert_eq!(Records::default().hear(long.as_bytes()), Heard::Nothing);
    // 260 encoded bytes that decode to 4: over the encoded one only.
    let padded = format!("state=done:title=Rmx1eA{}", "=".repeat(254));
    assert_eq!(Records::default().hear(padded.as_bytes()), Heard::Nothing);
    let key = "state=done:abcdefghijklmnopq=1";
    assert_eq!(Records::default().hear(key.as_bytes()), Heard::Nothing);
}

#[test]
fn a_label_of_nothing_that_shows_is_no_label() {
    // A Hangul filler and a braille blank.
    let records = heard(&["state=working:title=44Wk4qCA"]);
    assert_eq!(records.summary().unwrap().title, None);
    // A line separator voids the report.
    let mut records = Records::default();
    assert_eq!(records.hear(b"state=working:msg=YeKAqGI="), Heard::Nothing);
    // A word joiner (U+2060) and an isolate (U+2067) are dropped.
    let records = heard(&["state=working:msg=YeKBoGLigadj"]);
    assert_eq!(records.summary().unwrap().msg.as_deref(), Some("abc"));
}

#[test]
fn records_are_capped_and_the_stalest_goes() {
    let mut records = Records::default();
    for n in 0..MOST_RECORDS + 10 {
        records.hear(format!("state=working:id=r{n}").as_bytes());
    }
    assert_eq!(records.len(), MOST_RECORDS);
    assert!(!records.by_id.contains_key("r0"));
    assert!(
        records
            .by_id
            .contains_key(&format!("r{}", MOST_RECORDS + 9))
    );
    assert!(records.forget());
    assert!(!records.forget());
}

#[test]
fn base64_reads_with_and_without_padding() {
    assert_eq!(base64("Rmx1eA==").unwrap(), b"Flux");
    assert_eq!(base64("Rmx1eA").unwrap(), b"Flux");
    assert_eq!(base64("").unwrap(), b"");
    assert_eq!(base64("QQ==").unwrap(), b"A");
    assert!(base64("Q").is_none());
    assert!(base64("Rmx1eA===").is_none());
    assert!(base64("Rm x1").is_none());
}

/// The cap on a sequence is the most it may be, not one more.
#[test]
fn a_sequence_of_the_most_bytes_is_heard_and_one_more_is_not() {
    let body = |len: usize| format!("state=done:x={}", "a".repeat(len - 13));
    for (len, heard) in [
        (MOST_BYTES - 1, Heard::Report),
        (MOST_BYTES, Heard::Report),
        (MOST_BYTES + 1, Heard::Nothing),
    ] {
        let body = body(len);
        assert_eq!(body.len(), len);
        assert_eq!(Records::default().hear(body.as_bytes()), heard, "{len}");
    }
}

/// Stalest by when it was last reported, not by its name: a record
/// reported again is fresh.
#[test]
fn a_record_reported_again_is_not_the_stalest() {
    let mut records = Records::default();
    for n in 0..MOST_RECORDS {
        records.hear(format!("state=working:id=r{n}").as_bytes());
    }
    records.hear(b"state=done:id=r0");
    records.hear(b"state=working:id=new");
    let kept = ["r0", "r1", "r2", "new"].map(|id| records.by_id.contains_key(id));
    assert_eq!(
        (records.len(), kept),
        (MOST_RECORDS, [true, false, true, true])
    );
}

#[test]
fn every_state_and_kind_has_its_word() {
    let states = [
        ("idle", State::Idle),
        ("working", State::Working),
        ("done", State::Done),
        ("blocked", State::Blocked),
        ("error", State::Error),
    ];
    for (word, state) in states {
        let records = heard(&[&format!("state={word}")]);
        assert_eq!(records.summary().unwrap().state, state, "{word}");
    }
    let kinds = [
        ("permission", Kind::Permission),
        ("question", Kind::Question),
        ("auth", Kind::Auth),
    ];
    for (word, kind) in kinds {
        let records = heard(&[&format!("state=blocked:kind={word}")]);
        assert_eq!(records.summary().unwrap().kind, Some(kind), "{word}");
    }
}

/// A program's name is 1 to 32 bytes of letters, digits and `_.+-`;
/// any other is left off and the rest of the report stands.
#[test]
fn a_name_that_is_not_one_is_left_off() {
    let long = "a".repeat(32);
    let longer = "a".repeat(33);
    for (app, kept) in [
        ("claude-code_1.0+x", true),
        (long.as_str(), true),
        (longer.as_str(), false),
        ("", false),
        ("a,b", false),
        ("a/b", false),
    ] {
        let records = heard(&[&format!("state=working:app={app}")]);
        let summary = records.summary().expect("the report stands");
        assert_eq!(summary.app, kept.then(|| app.to_string()), "{app:?}");
    }
}

/// A value with a byte no value may hold is passed over, and what
/// the report said before it stands; an id like that voids it.
#[test]
fn a_value_with_a_stray_byte_is_passed_over() {
    let mut records = Records::default();
    let report = b"state=working:state=do ne:kind=a*b";
    assert_eq!(records.hear(report), Heard::Report);
    assert_eq!(records.summary().unwrap().state, State::Working);
    assert_eq!(records.hear(b"state=done:id=a,b"), Heard::Nothing);
    assert_eq!(records.len(), 1);
}

/// A key of the most bytes, and text of the most bytes both encoded
/// and decoded, are within the limits.
#[test]
fn what_is_exactly_at_a_limit_is_taken() {
    let mut records = Records::default();
    let key = "state=done:abcdefghijklmnop=1";
    assert_eq!(records.hear(key.as_bytes()), Heard::Report);
    // 256 encoded bytes, 192 decoded: a title's two limits.
    let title = format!("state=done:title={}", "QUFB".repeat(64));
    assert_eq!(records.hear(title.as_bytes()), Heard::Report);
    let shown = records.summary().unwrap().title.unwrap();
    assert_eq!(shown, "A".repeat(192));
}

/// The 64 digits in order stand for 0 to 63, six bits each.
#[test]
fn every_base64_digit_has_its_value() {
    let digits = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let values: Vec<u8> = (0..64).collect();
    let bytes: Vec<u8> = values
        .chunks(4)
        .flat_map(|v| {
            [
                (v[0] << 2) | (v[1] >> 4),
                (v[1] << 4) | (v[2] >> 2),
                (v[2] << 6) | v[3],
            ]
        })
        .collect();
    assert_eq!(base64(digits).unwrap(), bytes);
    assert_eq!(base64("+/+/").unwrap(), [0xFB, 0xFF, 0xBF]);
}
