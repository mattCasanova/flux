//! Where Flux stops keeping what git gave: the most lines of a diff,
//! and the end of output that was cut. What is not kept is said.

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
