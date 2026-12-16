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
