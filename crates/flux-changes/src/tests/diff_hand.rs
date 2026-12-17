//! Diffs written by hand: the edges real repositories seldom give,
//! and what git never writes, which is refused.

use crate::diff::{self, Body, FileChange, FileDiff, Hunk, Kind, Line, MOST_LINES, Mode, Span};
use crate::records::End;

const HEAD: &str = "diff --git a/f b/f\nindex 1111111..2222222 100644\n--- a/f\n+++ b/f\n";

fn read(text: &str) -> FileDiff {
    diff::parse(text.as_bytes(), End::Whole).unwrap()
}

/// The hunks of a diff's one part.
fn hunks(diff: &FileDiff) -> &[Hunk] {
    match &diff.parts[..] {
        [part] => match &part.body {
            Body::Hunks(hunks) => hunks,
            body => panic!("no hunks: {body:?}"),
        },
        parts => panic!("not one part: {parts:?}"),
    }
}

/// Each line as its mark, its two numbers and its text.
fn lines(hunk: &Hunk) -> Vec<(char, Option<usize>, Option<usize>, &str)> {
    hunk.lines
        .iter()
        .map(|line| {
            let mark = match line.kind {
                Kind::Context => ' ',
                Kind::Added => '+',
                Kind::Removed => '-',
            };
            (mark, line.old, line.new, line.text.as_str())
        })
        .collect()
}

#[test]
fn nothing_printed_is_no_change() {
    assert_eq!(read(""), FileDiff::default());
}

#[test]
fn a_line_that_looks_like_a_header_inside_a_hunk_is_a_line() {
    let text = format!("{HEAD}@@ -1,2 +1,2 @@ fn main() {{\n---- old\n context\n++++ new\n");
    let diff = read(&text);
    let [hunk] = hunks(&diff) else { panic!() };
    assert_eq!(
        (hunk.old, hunk.new),
        (Span { start: 1, count: 2 }, Span { start: 1, count: 2 })
    );
    assert_eq!(hunk.function, "fn main() {");
    assert_eq!(
        lines(hunk),
        vec![
            ('-', Some(1), None, "--- old"),
            (' ', Some(2), Some(1), "context"),
            ('+', None, Some(2), "+++ new"),
        ]
    );
    assert_eq!((diff.added, diff.removed, diff.left_out), (1, 1, 0));
}

#[test]
fn hunks_with_no_context_and_counts_left_out_are_numbered() {
    let text = format!("{HEAD}@@ -3 +3 @@\n-three\n+THREE\n@@ -9,0 +10,2 @@\n+ten\n+eleven\n");
    let diff = read(&text);
    let [first, second] = hunks(&diff) else {
        panic!()
    };
    assert_eq!(
        lines(first),
        vec![('-', Some(3), None, "three"), ('+', None, Some(3), "THREE")]
    );
    assert_eq!(second.old, Span { start: 9, count: 0 });
    assert_eq!(
        lines(second),
        vec![
            ('+', None, Some(10), "ten"),
            ('+', None, Some(11), "eleven")
        ]
    );
}

#[test]
fn a_new_file_of_one_line_is_one_added_line() {
    let text = "diff --git a/n b/n\nnew file mode 100755\nindex 0000000..3333333\n--- /dev/null\n+++ b/n\n@@ -0,0 +1 @@\n+only\n";
    let diff = read(text);
    assert_eq!(diff.parts[0].file, FileChange::Added(Mode(0o100_755)));
    assert_eq!(lines(&hunks(&diff)[0]), vec![('+', None, Some(1), "only")]);
}

#[test]
fn a_file_with_no_newline_at_its_end_on_both_sides_marks_both_lines() {
    let text = format!(
        "{HEAD}@@ -1,2 +1,2 @@\n same\n-old\n\\ No newline at end of file\n+new\n\\ No newline at end of file\n"
    );
    let diff = read(&text);
    let marked: Vec<bool> = hunks(&diff)[0]
        .lines
        .iter()
        .map(|line| line.no_newline)
        .collect();
    assert_eq!(marked, [false, true, true]);
}

#[test]
fn a_carriage_return_and_bytes_that_are_not_text_are_said_not_hidden() {
    let mut text = format!("{HEAD}@@ -1,2 +1,2 @@\n-dos\r\n").into_bytes();
    text.extend_from_slice(b"+caf\xe9\n \n");
    let diff = diff::parse(&text, End::Whole).unwrap();
    let got: Vec<&Line> = hunks(&diff)[0].lines.iter().collect();
    assert_eq!(
        (got[0].text.as_str(), got[0].crlf, got[0].lossy),
        ("dos", true, false)
    );
    assert_eq!(
        (got[1].text.as_str(), got[1].crlf, got[1].lossy),
        ("caf\u{fffd}", false, true)
    );
    assert_eq!((got[2].kind, got[2].text.as_str()), (Kind::Context, ""));
}

#[test]
fn an_empty_line_in_a_hunk_is_an_empty_line_around_the_change() {
    // What `diff.suppressBlankEmpty` writes: no space before it.
    let text = format!("{HEAD}@@ -1,2 +1,2 @@\n\n-a\n+b\n");
    assert_eq!(
        lines(&hunks(&read(&text))[0])[0],
        (' ', Some(1), Some(1), "")
    );
}

#[test]
fn past_the_most_lines_the_rest_are_counted_not_kept() {
    let count = MOST_LINES + 7;
    let mut text = format!("{HEAD}@@ -0,0 +1,{count} @@\n");
    text.push_str(&"+x\n".repeat(count));
    text.push_str("\\ No newline at end of file\n");
    let diff = read(&text);
    assert_eq!(hunks(&diff)[0].lines.len(), MOST_LINES);
    assert_eq!((diff.added, diff.left_out), (count, 7));
    assert!(
        hunks(&diff)[0].lines.iter().all(|line| !line.no_newline),
        "the marked line was left out"
    );
}

#[test]
fn a_hunk_opened_past_the_most_lines_keeps_nothing() {
    let mut text = format!("{HEAD}@@ -0,0 +1,{MOST_LINES} @@\n");
    text.push_str(&"+x\n".repeat(MOST_LINES));
    text.push_str("@@ -10 +2001 @@\n-y\n+z\n");
    let diff = read(&text);
    assert_eq!(hunks(&diff).len(), 1);
    assert_eq!(
        (diff.added, diff.removed, diff.left_out),
        (MOST_LINES + 1, 1, 2)
    );
}

#[test]
fn only_a_mode_changed() {
    let diff = read("diff --git a/run b/run\nold mode 100644\nnew mode 100755\n");
    assert_eq!(diff.parts[0].mode, Some((Mode(0o100_644), Mode(0o100_755))));
    assert_eq!(diff.parts[0].body, Body::Nothing);
}

#[test]
fn a_rename_and_a_binary_file_are_told_by_their_headers() {
    let text = "diff --git a/a b/b\nsimilarity index 100%\nrename from a\nrename to b\n\
                diff --git a/c b/d\nsimilarity index 75%\ncopy from c\ncopy to d\nindex 1..2 100644\nBinary files a/c and b/d differ\n";
    let diff = read(text);
    let told: Vec<_> = diff
        .parts
        .iter()
        .map(|part| (part.file, part.similarity, &part.body))
        .collect();
    assert_eq!(
        told,
        vec![
            (FileChange::Renamed, Some(100), &Body::Nothing),
            (FileChange::Copied, Some(75), &Body::Binary)
        ]
    );
}

#[test]
fn of_output_that_was_cut_the_hunk_cut_short_is_kept_as_far_as_it_goes() {
    let text = format!("{HEAD}@@ -1,3 +1,3 @@\n a\n-b\n+par");
    let diff = diff::parse(text.as_bytes(), End::Cut).unwrap();
    assert!(diff.cut);
    assert_eq!(lines(&hunks(&diff)[0]).len(), 2);
}

/// Each text is refused at its line, for its reason.
fn refused_at(cases: &[(String, usize, &str)]) {
    for (text, at, why) in cases {
        let unread = diff::parse(text.as_bytes(), End::Whole).unwrap_err();
        assert_eq!((unread.at, unread.why), (*at, *why), "{text:?}");
    }
}

#[test]
fn a_header_git_does_not_write_is_refused_and_its_line_named() {
    refused_at(&[
        ("hello\n".to_owned(), 1, "a line before any `diff --git`"),
        (
            "diff --git a/f b/f\nwhat is this\n".to_owned(),
            2,
            "a header line git does not write",
        ),
        (
            "diff --git a/f b/f\nnew mode 100755\n".to_owned(),
            2,
            "`new mode` with no `old mode` before it",
        ),
        (
            "diff --git a/f b/f\nsimilarity index 101%\n".to_owned(),
            2,
            "a similarity over 100%",
        ),
        (
            "diff --git a/f b/f\nBinary files a/f and b/f are not alike\n".to_owned(),
            2,
            "a header line git does not write",
        ),
        (
            "diff --git a/f b/f\nthe two differ\n".to_owned(),
            2,
            "a header line git does not write",
        ),
        (
            "diff --git a/f b/f\nnew file mode 10064x\n".to_owned(),
            2,
            "a mode that is not octal digits",
        ),
        (
            "diff --git a/f b/f\nnew file mode \n".to_owned(),
            2,
            "a mode that is not octal digits",
        ),
    ]);
}

#[test]
fn a_hunk_git_does_not_write_is_refused_and_its_line_named() {
    refused_at(&[
        (
            format!("{HEAD}@@ -1 +1 @@\n a\n b\n"),
            7,
            "a line after a hunk that opens no hunk and no part",
        ),
        (
            format!("{HEAD}@@ -1,2 +1 @@\n-a\n+b\n+c\n"),
            8,
            "more lines than the hunk's header says",
        ),
        (
            format!("{HEAD}@@ -1 +1 @@\n*a\n"),
            6,
            "a line in a hunk that starts with none of ` `, `-`, `+`",
        ),
        (
            format!("{HEAD}@@ -1 +1 @\n"),
            5,
            "a hunk header with no closing `@@`",
        ),
        (
            format!("{HEAD}@@ -1 2 @@\n"),
            5,
            "a hunk header whose second range has no `+`",
        ),
        (
            format!("{HEAD}@@ -1,x +1 @@\n"),
            5,
            "a number that is not decimal digits",
        ),
        (
            format!("{HEAD}@@ -1 +1 @@x\n"),
            5,
            "text right after the closing `@@`",
        ),
        (
            format!("{HEAD}\\ No newline at end of file\n"),
            5,
            "`\\` outside a hunk",
        ),
        (
            format!("{HEAD}@@ -1,2 +1,2 @@\n-a\n\\ hello\n+b\n c\n"),
            7,
            "a `\\` line that is not `\\ No newline at end of file`",
        ),
        (
            format!("{HEAD}@@ -1 +1 @@\n-a\n+b\n\\ No newline\n"),
            8,
            "a `\\` line that is not `\\ No newline at end of file`",
        ),
    ]);
}

#[test]
fn a_diff_that_ends_where_it_should_not_is_refused() {
    let cases: [(String, &str); 4] = [
        (
            format!("{HEAD}@@ -1,2 +1,2 @@\n a\n"),
            "the diff ends inside a hunk",
        ),
        (
            "diff --git a/f b/f\nold mode 100644\n".to_owned(),
            "`old mode` with no `new mode` after it",
        ),
        (
            format!("{HEAD}@@ -1 +1 @@\n-a"),
            "the output ends inside a record",
        ),
        (
            "diff --git a/f b/f\nBinary files a/f and b/f differ\n@@ -1 +1 @@\n-a\n+b\n".to_owned(),
            "a hunk in a binary file",
        ),
    ];
    for (text, why) in cases {
        let unread = diff::parse(text.as_bytes(), End::Whole).unwrap_err();
        assert_eq!(unread.why, why, "{text:?}");
    }
}
