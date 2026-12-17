//! Where Flux stops keeping what git gave: the most lines of a diff,
//! the end of output that was cut, the most bytes of a line. What is
//! not kept is said.

use crate::diff::{self, Body, FileDiff, Hunk, MOST_LINES};
use crate::records::End;

const HEAD: &str = "diff --git a/f b/f\nindex 1111111..2222222 100644\n--- a/f\n+++ b/f\n";

fn kept_hunks(diff: &FileDiff) -> Vec<&Hunk> {
    diff.parts
        .iter()
        .flat_map(|part| match &part.body {
            Body::Hunks(hunks) => hunks.iter().collect(),
            Body::Nothing | Body::Binary => Vec::new(),
        })
        .collect()
}

/// Each hunk's count of lines kept and whether it is cut, and the
/// lines left out; a cut hunk with nothing left out fails.
fn kept(text: &str, end: End) -> (Vec<(usize, bool)>, usize) {
    let diff = diff::parse(text.as_bytes(), end).unwrap();
    let hunks: Vec<(usize, bool)> = kept_hunks(&diff)
        .iter()
        .map(|hunk| (hunk.lines.len(), hunk.cut))
        .collect();
    assert!(
        !hunks.iter().any(|(_, cut)| *cut) || diff.left_out > 0,
        "a cut hunk and nothing left out: {text:?}"
    );
    (hunks, diff.left_out)
}

#[test]
fn a_hunk_the_most_lines_end_inside_is_cut() {
    let count = MOST_LINES + 7;
    let mut text = format!("{HEAD}@@ -0,0 +1,{count} @@\n");
    text.push_str(&"+x\n".repeat(count));
    assert_eq!(kept(&text, End::Whole), (vec![(MOST_LINES, true)], 7));
}

#[test]
fn a_hunk_that_ends_at_the_most_lines_is_whole() {
    let mut text = format!("{HEAD}@@ -0,0 +1,{MOST_LINES} @@\n");
    text.push_str(&"+x\n".repeat(MOST_LINES));
    let whole = kept(&text, End::Whole);
    assert_eq!(whole, (vec![(MOST_LINES, false)], 0));
    text.push_str("@@ -10 +2001 @@\n-y\n+z\n");
    assert_eq!(kept(&text, End::Whole), (vec![(MOST_LINES, false)], 2));
}

#[test]
fn a_hunk_git_s_output_was_cut_inside_is_cut() {
    let head = format!("{HEAD}@@ -1,3 +1,4 @@\n");
    // Two lines read: one left of the old side's three, three of the
    // new side's four. At least three lines were still to come.
    let text = format!("{head} a\n-b\n+par");
    assert_eq!(kept(&text, End::Cut), (vec![(2, true)], 3));
    // Cut just after its `@@` line.
    assert_eq!(kept(&head, End::Cut), (vec![(0, true)], 4));
    // Lines of one side only still to come.
    let removed = format!("{HEAD}@@ -1,3 +0,0 @@\n-a\n");
    assert_eq!(kept(&removed, End::Cut), (vec![(1, true)], 2));
    // The output was cut after the hunk's end: it is whole.
    let ended = format!("{HEAD}@@ -1 +1 @@\n-a\n+b\ndiff --git a/g b/g\nind");
    assert_eq!(kept(&ended, End::Cut), (vec![(2, false)], 0));
}

#[test]
fn a_hunk_past_the_most_lines_that_was_cut_counts_what_was_to_come() {
    let mut text = format!("{HEAD}@@ -0,0 +1,{MOST_LINES} @@\n");
    text.push_str(&"+x\n".repeat(MOST_LINES));
    text.push_str("@@ -10,5 +2001,5 @@\n y\n");
    assert_eq!(kept(&text, End::Cut), (vec![(MOST_LINES, false)], 5));
}

/// One added line of `bytes`, as kept: its text, whether it is cut,
/// whether it is lossy, and whether it ended with a carriage return.
fn one_line(bytes: &[u8]) -> (String, bool, bool, bool) {
    let text = [format!("{HEAD}@@ -0,0 +1 @@\n+").as_bytes(), bytes, b"\n"].concat();
    let diff = diff::parse(&text, End::Whole).unwrap();
    let line = &kept_hunks(&diff)[0].lines[0];
    (line.text.clone(), line.cut, line.lossy, line.crlf)
}

fn x(count: usize) -> String {
    "x".repeat(count)
}

#[test]
fn a_line_is_kept_to_4096_bytes_and_cut_past_them() {
    let whole = (x(4096), false, false, false);
    assert_eq!(one_line(x(4096).as_bytes()), whole);
    let cut = (x(4096), true, false, false);
    assert_eq!(one_line(x(4097).as_bytes()), cut);
    let windows = format!("{}\r", x(5000));
    assert_eq!(one_line(windows.as_bytes()), (x(4096), true, false, true));
}

#[test]
fn a_cut_inside_a_character_backs_off_to_its_start() {
    // Two bytes, three and four: the 4,097th byte is each byte of the
    // character but its first, in turn.
    for c in ["é", "€", "😀"] {
        for back in 1..c.len() {
            let line = format!("{}{c}tail", x(4096 - back));
            assert_eq!(
                one_line(line.as_bytes()),
                (x(4096 - back), true, false, false),
                "{c} begun {back} back"
            );
        }
    }
}

#[test]
fn a_character_whole_at_the_cut_is_kept() {
    // `é` ends at the 4,096th byte; a byte that would go on with a
    // character, but goes on with none, comes next.
    let line = [format!("{}é", x(4094)).as_bytes(), &[0x80], b"tail"].concat();
    assert_eq!(
        one_line(&line),
        (format!("{}é", x(4094)), true, false, false)
    );
}

#[test]
fn bytes_that_are_not_text_are_cut_where_they_lie() {
    let fffd = |count| char::REPLACEMENT_CHARACTER.to_string().repeat(count);
    // No character starts near the cut, or none for 96 bytes before.
    assert_eq!(one_line(&[0x80; 5000]), (fffd(4096), true, true, false));
    let line = [x(4000).as_bytes(), &[0x80; 1000]].concat();
    let kept = format!("{}{}", x(4000), fffd(96));
    assert_eq!(one_line(&line), (kept, true, true, false));
    // One that does, but is whole: the stray byte after it is shown.
    let line = [x(4095).as_bytes(), &[0x80; 5]].concat();
    let kept = format!("{}{}", x(4095), fffd(1));
    assert_eq!(one_line(&line), (kept, true, true, false));
}

/// The one question the page asks of a diff.
fn whole(text: &str, end: End) -> bool {
    diff::parse(text.as_bytes(), end).unwrap().whole()
}

#[test]
fn a_diff_with_all_git_gave_is_whole() {
    let text = format!("{HEAD}@@ -1 +1 @@\n-a\n+b\n\\ No newline at end of file\n");
    assert!(whole(&text, End::Whole));
    assert!(whole("", End::Whole));
}

/// git's output was cut after a hunk's last line, inside the
/// no-newline mark: no hunk is cut and nothing is left out, but the
/// diff is not whole, and `no_newline` says nothing.
#[test]
fn a_diff_cut_after_its_last_line_is_not_whole() {
    let text = format!("{HEAD}@@ -1 +1 @@\n-a\n+b\n\\ No new");
    let diff = diff::parse(text.as_bytes(), End::Cut).unwrap();
    assert_eq!(kept(&text, End::Cut), (vec![(2, false)], 0));
    assert!(!diff.whole());
}

/// A hunk that opened past the most lines is in no hunk's flag, only
/// in `left_out`: the diff is not whole.
#[test]
fn a_diff_missing_a_hunk_past_the_most_lines_is_not_whole() {
    let mut text = format!("{HEAD}@@ -0,0 +1,{MOST_LINES} @@\n");
    text.push_str(&"+x\n".repeat(MOST_LINES));
    text.push_str("@@ -10 +2001 @@\n-y\n+z\n");
    assert_eq!(kept(&text, End::Whole), (vec![(MOST_LINES, false)], 2));
    assert!(!whole(&text, End::Whole));
}

#[test]
fn a_diff_with_a_line_cut_short_is_not_whole() {
    let text = format!("{HEAD}@@ -0,0 +1 @@\n+{}\n", x(4097));
    assert!(!whole(&text, End::Whole));
}

/// git writes 80 bytes of the function a hunk is in at most. Up to
/// the most bytes of a line are taken; past them, the header is not
/// git's.
#[test]
fn a_function_s_text_past_the_most_bytes_of_a_line_is_refused() {
    let header = |function: &str| format!("{HEAD}@@ -1 +1 @@ {function}\n-a\n+b\n");
    let diff = diff::parse(header(&x(4096)).as_bytes(), End::Whole).unwrap();
    assert_eq!(kept_hunks(&diff)[0].function, x(4096));
    let refused = diff::parse(header(&x(4097)).as_bytes(), End::Whole).unwrap_err();
    assert_eq!(
        (refused.at, refused.why),
        (5, "a function's text longer than git writes")
    );
}
