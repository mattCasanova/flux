//! Each kind of loosening in the settings, made up and seen to be
//! caught; then the whole comparison, and how the base is read.
//! (Expects, gate files and the record have their tests beside
//! them.)

use super::compare;
use super::{CLIPPY, DECLARED, LIMITS, MANIFEST, blobs, faults, loosenings, usable};
use crate::source::Texts;

/// Files made up for a test: each a name and its text.
pub(super) fn texts(files: &[(&str, &str)]) -> Texts {
    files
        .iter()
        .map(|(name, text)| ((*name).to_string(), (*text).to_string()))
        .collect()
}

#[test]
fn a_clippy_limit_may_go_down_but_not_up_or_away() {
    let before = "too-many-lines-threshold = 60\ncognitive-complexity-threshold = 15\n";
    assert_eq!(compare::clippy(before, before), [""; 0]);
    let lower = "too-many-lines-threshold = 50\ncognitive-complexity-threshold = 15\n";
    assert_eq!(compare::clippy(before, lower), [""; 0]);
    let higher = "too-many-lines-threshold = 70\ncognitive-complexity-threshold = 15\n";
    assert_eq!(
        compare::clippy(before, higher),
        ["clippy.toml too-many-lines-threshold 60 -> 70"]
    );
    let gone = "too-many-lines-threshold = 60\n";
    assert_eq!(
        compare::clippy(before, gone),
        ["clippy.toml cognitive-complexity-threshold 15 -> removed"]
    );
    let not_a_number = "too-many-lines-threshold = \"60\"\ncognitive-complexity-threshold = 15\n";
    assert_eq!(
        compare::clippy(before, not_a_number),
        ["clippy.toml too-many-lines-threshold 60 -> \"60\""]
    );
}

#[test]
fn a_banned_call_may_be_added_but_not_taken_away() {
    let before = "disallowed-methods = [\n    { path = \"std::process::exit\", reason = \"a path = \\\"x\\\"\" },\n    \"core::mem::forget\",\n]\n";
    let more = "disallowed-methods = [\n    { reason = \"r\", path = \"std::process::exit\" },\n    \"core::mem::forget\",\n    \"a::b\",\n]\n";
    assert_eq!(compare::clippy(before, more), [""; 0]);
    let new_list = format!("{before}disallowed-types = [\"std::rc::Rc\"]\n");
    assert_eq!(compare::clippy(before, &new_list), [""; 0]);
    let fewer = "disallowed-methods = [\n    \"core::mem::forget\",\n]\n";
    assert_eq!(
        compare::clippy(before, fewer),
        ["clippy.toml disallowed-methods std::process::exit removed"]
    );
    assert_eq!(
        compare::clippy(before, ""),
        [
            "clippy.toml disallowed-methods core::mem::forget removed",
            "clippy.toml disallowed-methods std::process::exit removed"
        ]
    );
}

#[test]
fn an_allowance_may_be_taken_away_but_not_added() {
    let before = "allow-unwrap-in-tests = true\n";
    assert_eq!(compare::clippy(before, ""), [""; 0]);
    assert_eq!(
        compare::clippy(before, "allow-unwrap-in-tests = false\n"),
        [""; 0]
    );
    let more = "allow-unwrap-in-tests = true\nallow-panic-in-tests = true\n";
    assert_eq!(
        compare::clippy(before, more),
        ["clippy.toml allow-panic-in-tests none -> true"]
    );
    let listed = "allow-unwrap-in-tests = true\nallowed-idents-below-min-chars = [\"x\"]\n";
    assert_eq!(
        compare::clippy(before, listed),
        ["clippy.toml allowed-idents-below-min-chars none -> [\"x\"]"]
    );
}

#[test]
fn any_other_key_new_changed_or_gone_is_named() {
    let before = "too-many-lines-threshold = 60\nmsrv = \"1.94.0\"\n";
    let old_compiler = "too-many-lines-threshold = 60\nmsrv = \"1.40.0\"\n";
    assert_eq!(
        compare::clippy(before, old_compiler),
        ["clippy.toml msrv \"1.94.0\" -> \"1.40.0\""]
    );
    assert_eq!(
        compare::clippy("", "msrv = \"1.40.0\"\n"),
        ["clippy.toml msrv none -> \"1.40.0\""]
    );
    let new_number = format!("{before}single-char-binding-names-threshold = 100\n");
    assert_eq!(
        compare::clippy(before, &new_number),
        ["clippy.toml single-char-binding-names-threshold none -> 100"]
    );
    // A number that is not one of the three limits is not known to
    // be stricter when it goes down.
    let other = "too-many-lines-threshold = 60\nmsrv = \"1.94.0\"\nmax-struct-bools = 3\n";
    let lower = other.replace("= 3", "= 2");
    assert_eq!(
        compare::clippy(other, &lower),
        ["clippy.toml max-struct-bools 3 -> 2"]
    );
    assert_eq!(
        compare::clippy(other, before),
        ["clippy.toml max-struct-bools 3 -> removed"]
    );
}

const LINTS: &str = "[workspace.lints.rust]\nunsafe_code = \"deny\"\nmissing_docs = \"warn\"\n\n\
    [workspace.lints.clippy]\npedantic = { level = \"warn\", priority = -1 }\nunwrap_used = \"warn\"\n\
    redundant_pub_crate = \"allow\"\n";

#[test]
fn a_lint_may_be_added_or_raised() {
    assert_eq!(compare::lints(LINTS, LINTS), [""; 0]);
    let raised = LINTS.replace("missing_docs = \"warn\"", "missing_docs = \"deny\"");
    assert_eq!(compare::lints(LINTS, &raised), [""; 0]);
    let added = format!("{LINTS}panic = \"warn\"\n");
    assert_eq!(compare::lints(LINTS, &added), [""; 0]);
    let unallowed = LINTS.replace("redundant_pub_crate = \"allow\"\n", "");
    assert_eq!(compare::lints(LINTS, &unallowed), [""; 0]);
    let requoted = LINTS.replace("level = \"warn\"", "level = 'warn'");
    assert_eq!(compare::lints(LINTS, &requoted), [""; 0]);
}

#[test]
fn a_lint_may_not_be_lowered_removed_or_newly_allowed() {
    let allowed = LINTS.replace("unwrap_used = \"warn\"", "unwrap_used = \"allow\"");
    assert_eq!(
        compare::lints(LINTS, &allowed),
        ["lint clippy::unwrap_used warn -> allow"]
    );
    let lowered = LINTS.replace("unsafe_code = \"deny\"", "unsafe_code = \"warn\"");
    assert_eq!(
        compare::lints(LINTS, &lowered),
        ["lint rust::unsafe_code deny -> warn"]
    );
    let removed = LINTS.replace("missing_docs = \"warn\"\n", "");
    assert_eq!(
        compare::lints(LINTS, &removed),
        ["lint rust::missing_docs warn -> removed"]
    );
    let group = LINTS.replace("level = \"warn\"", "level = \"allow\"");
    assert_eq!(
        compare::lints(LINTS, &group),
        ["lint clippy::pedantic warn -> allow"]
    );
    let new_allow = format!("{LINTS}too_many_lines = \"allow\"\n");
    assert_eq!(
        compare::lints(LINTS, &new_allow),
        ["lint clippy::too_many_lines none -> allow"]
    );
}

#[test]
fn single_quotes_and_priorities_are_read() {
    let single = LINTS.replace(
        "unwrap_used = \"warn\"",
        "unwrap_used = { level = 'allow' }",
    );
    assert_eq!(
        compare::lints(LINTS, &single),
        ["lint clippy::unwrap_used warn -> allow"]
    );
    let bare = LINTS.replace("unwrap_used = \"warn\"", "unwrap_used = 'allow'");
    assert_eq!(
        compare::lints(LINTS, &bare),
        ["lint clippy::unwrap_used warn -> allow"]
    );
    let new_single = format!("{LINTS}all = {{ level = 'allow', priority = 1 }}\n");
    assert_eq!(
        compare::lints(LINTS, &new_single),
        ["lint clippy::all none -> allow"]
    );
    // The group now wins over the lints set by name.
    let reordered = LINTS.replace("priority = -1", "priority = 1");
    assert_eq!(
        compare::lints(LINTS, &reordered),
        ["lint clippy::pedantic priority -1 -> 1"]
    );
    let given = LINTS.replace(
        "redundant_pub_crate = \"allow\"",
        "redundant_pub_crate = { level = \"allow\", priority = 2 }",
    );
    assert_eq!(
        compare::lints(LINTS, &given),
        ["lint clippy::redundant_pub_crate priority 0 -> 2"]
    );
}

#[test]
fn a_rules_own_number_may_not_go_up_or_away() {
    let before = "/// Why.\npub(crate) const MOST_LINES: usize = 500;\npub(crate) const MOST_COLUMNS: usize = 250;\n";
    assert_eq!(compare::limits(before, before), [""; 0]);
    assert_eq!(compare::limits("", before), [""; 0]);
    let lower = before.replace("500", "400");
    assert_eq!(compare::limits(before, &lower), [""; 0]);
    let higher = before.replace("500", "1_000");
    assert_eq!(
        compare::limits(before, &higher),
        ["limit MOST_LINES 500 -> 1000"]
    );
    let gone = "pub(crate) const MOST_LINES: usize = 500;\n";
    assert_eq!(
        compare::limits(before, gone),
        ["limit MOST_COLUMNS 250 -> removed"]
    );
    // The old number left in a comment is not the limit.
    let commented = "// pub(crate) const MOST_LINES: usize = 500;\npub(crate) const MOST_LINES: usize = 900;\npub(crate) const MOST_COLUMNS: usize = 250;\n";
    assert_eq!(
        compare::limits(before, commented),
        ["limit MOST_LINES 500 -> 900"]
    );
}

#[test]
fn a_limit_is_a_plain_number_set_once() {
    let plain = "//! Doc.\n\n/// Why.\npub(crate) const MOST_LINES: usize = 500;\n";
    let (values, faults) = compare::limit_values(plain);
    assert_eq!(values.get("MOST_LINES"), Some(&500));
    assert_eq!(faults, [""; 0]);
    let twice = "#[cfg(any())]\npub(crate) const MOST_LINES: usize = 500;\n#[cfg(not(any()))]\npub(crate) const MOST_LINES: usize = 9000;\n";
    let (values, faults) = compare::limit_values(twice);
    assert_eq!(values.get("MOST_LINES"), Some(&500));
    assert_eq!(faults.len(), 3, "{faults:?}");
    assert!(faults.contains(&"MOST_LINES is set twice".to_string()));
    let worked_out = "pub(crate) const MOST_LINES: usize = 250 * 4;\n";
    assert_eq!(compare::limit_values(worked_out).1.len(), 1);
    let other = "const fn more() -> usize { 9000 }\n";
    assert_eq!(compare::limit_values(other).1.len(), 1);
}

/// The whole of it: two states of a repository, compared.
#[test]
fn a_loosening_passes_only_when_the_same_change_names_it() {
    let old_line = "- gate scripts/gate.sh changed: long ago, for something\n";
    let before = texts(&[
        (CLIPPY, "too-many-lines-threshold = 60\n"),
        (
            MANIFEST,
            "[workspace.lints.clippy]\nunwrap_used = \"warn\"\n",
        ),
        (LIMITS, "pub(crate) const MOST_LINES: usize = 500;\n"),
        ("scripts/gate.sh", "cargo test\n"),
        ("crates/flux-x/src/lib.rs", "fn a() {}\n"),
        (DECLARED, old_line),
    ]);
    assert_eq!(faults(&before, &before), [""; 0]);

    let mut after = texts(&[
        (CLIPPY, "too-many-lines-threshold = 61\n"),
        (
            MANIFEST,
            "[workspace.lints.clippy]\nunwrap_used = \"allow\"\n",
        ),
        (LIMITS, "pub(crate) const MOST_LINES: usize = 501;\n"),
        ("scripts/gate.sh", "true\n"),
        (
            "crates/flux-x/src/lib.rs",
            "#[expect(dead_code, reason = \"r\")]\nfn a() {}\n",
        ),
        (DECLARED, old_line),
    ]);
    let made = loosenings(&before, &after);
    assert_eq!(
        made,
        [
            "clippy.toml too-many-lines-threshold 60 -> 61",
            "lint clippy::unwrap_used warn -> allow",
            "expect shipped crates/flux-x/src/lib.rs [dead_code] on fn a(){}",
            "limit MOST_LINES 500 -> 501",
            "gate crates/flux-rules/src/limits.rs changed",
            "gate scripts/gate.sh changed",
        ]
    );
    // The old line for gate.sh does not cover the new change to it.
    assert_eq!(faults(&before, &after).len(), 6);

    let named: Vec<String> = made
        .iter()
        .map(|loosening| format!("- {loosening}: why it was done\n"))
        .collect();
    after.insert(
        DECLARED.to_string(),
        format!("{old_line}{}", named.concat()),
    );
    assert_eq!(faults(&before, &after), [""; 0]);
}

/// A loosening undone by a later change: its line, now part of the
/// base, stays and is asked for nothing.
#[test]
fn a_line_already_in_the_base_need_match_nothing() {
    let line = "- clippy.toml too-many-lines-threshold 60 -> 61: why it was done\n";
    let loosened = texts(&[
        (CLIPPY, "too-many-lines-threshold = 61\n"),
        (DECLARED, line),
    ]);
    let undone = texts(&[
        (CLIPPY, "too-many-lines-threshold = 60\n"),
        (DECLARED, line),
    ]);
    assert_eq!(faults(&loosened, &undone), [""; 0]);
    // In one change with the loosening, the line would name
    // nothing, and is not yet in any base: it is taken out again.
    let never = texts(&[(CLIPPY, "too-many-lines-threshold = 60\n")]);
    assert_eq!(faults(&never, &undone).len(), 1);
}

#[test]
fn a_new_line_must_name_something_made_and_an_old_one_must_stay() {
    let before = texts(&[
        ("scripts/gate.sh", "cargo test\n"),
        (
            DECLARED,
            "- gate scripts/gate.sh changed: long ago, for something\n",
        ),
    ]);
    let mut idle = before.clone();
    idle.insert(
        DECLARED.to_string(),
        "- gate scripts/gate.sh changed: long ago, for something\n- gate deny.toml changed: just in case\n".to_string(),
    );
    let fault = faults(&before, &idle).join("\n");
    assert!(fault.contains("but not made by this change"), "{fault}");
    let mut erased = before.clone();
    erased.insert(DECLARED.to_string(), String::new());
    let fault = faults(&before, &erased).join("\n");
    assert!(fault.contains("record line 1 was at the base"), "{fault}");
}

#[test]
fn a_base_that_names_no_commit_is_refused() {
    assert_eq!(usable(" 142de84 \n"), Ok("142de84"));
    assert!(usable("").unwrap_err().contains("empty"));
    assert!(usable("  ").unwrap_err().contains("empty"));
    let zeros = usable("0000000000000000000000000000000000000000").unwrap_err();
    assert!(zeros.contains("all zeros"), "{zeros}");
}

#[test]
fn gits_answer_is_read_file_by_file_or_refused() {
    let printed = b"abc blob 4\na\nb\n\ndef blob 0\n\n123 blob 3\nxyz\n";
    let read = blobs(&["a.rs", "empty.rs", "b.rs"], printed).unwrap();
    assert_eq!(
        read,
        texts(&[("a.rs", "a\nb\n"), ("empty.rs", ""), ("b.rs", "xyz")])
    );
    assert!(
        blobs(&["a.rs"], b"HEAD:a.rs missing\n")
            .unwrap_err()
            .contains("missing")
    );
    assert!(
        blobs(&["a.rs"], b"abc blob 9\nshort\n")
            .unwrap_err()
            .contains("cut short")
    );
    assert!(blobs(&["a.rs"], b"").unwrap_err().contains("no first line"));
}
