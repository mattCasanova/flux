//! Every `#[expect(…)]`, read, not counted.
//!
//! An expect is a lint let past in one place. A count would let one
//! be widened (another lint added to it, or moved from a statement
//! to a whole module) with the number unchanged. So each is known
//! by its file, the lints it names, and what it stands on, and one
//! that was not there before is named in `loosened.md`.

use std::collections::BTreeMap;

use crate::attrs;
use crate::source::{SourceFile, Tree};

/// The expects of one file, each as the words that name it.
fn of_file(file: &SourceFile) -> Vec<String> {
    let code = &file.squeezed;
    let mut found = Vec::new();
    for (at, text) in code.attribute_texts() {
        let kind = if file.in_tests(at) {
            "tests"
        } else {
            "shipped"
        };
        let on = if !text.starts_with("#![") {
            code.rest_of_line(code.past_attributes(at + text.len()))
        } else if code.slice(0..at).contains('{') {
            "the module around it"
        } else {
            "the file"
        };
        for lints in attrs::expect_lints(text) {
            let lints = lints.join(", ");
            found.push(format!("expect {kind} {} [{lints}] on {on}", file.name));
        }
    }
    found
}

/// Every expect in the tree, and how many times each is there (two
/// like statements in one file may each carry the same one).
pub(super) fn all(tree: &Tree) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for expect in tree.files.iter().flat_map(of_file) {
        *counts.entry(expect).or_insert(0) += 1;
    }
    counts
}

/// The expects there now that were not there before. One taken
/// away needs no naming.
pub(super) fn added(before: &Tree, after: &Tree) -> Vec<String> {
    let before = all(before);
    all(after)
        .into_iter()
        .filter(|(expect, count)| *count > before.get(expect).copied().unwrap_or(0))
        .map(|(expect, _)| expect)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::Texts;

    fn tree(files: &[(&str, &str)]) -> Tree {
        let texts: Texts = files
            .iter()
            .map(|(name, text)| ((*name).to_string(), (*text).to_string()))
            .collect();
        Tree::of(&texts)
    }

    const LIB: &str = "crates/flux-x/src/lib.rs";

    #[test]
    fn an_expect_is_known_by_its_file_its_lints_and_what_it_stands_on() {
        let shipped = "#[expect(clippy::b, clippy::a, reason = \"r\")]\nfn a(x: u8) {}\n\
            #[cfg_attr(unix, expect(dead_code, reason = \"r\"))]\nfn b() { c.expect(\"#[expect(x)]\") }\n\
            #[cfg(test)]\nmod tests {\n    #[expect(clippy::c, reason = \"r\")]\n    fn t() {}\n}\n";
        let tests = "#![expect(clippy::d, reason = \"r\")]\nmod m {\n    #![expect(clippy::e, reason = \"r\")]\n}\n";
        let found: Vec<String> = all(&tree(&[
            (LIB, shipped),
            ("crates/flux-x/tests/t.rs", tests),
        ]))
        .into_keys()
        .collect();
        assert_eq!(
            found,
            [
                "expect shipped crates/flux-x/src/lib.rs [clippy::a, clippy::b] on fn a(x:u8){}",
                "expect shipped crates/flux-x/src/lib.rs [dead_code] on fn b(){c.expect(\"\")}",
                "expect tests crates/flux-x/src/lib.rs [clippy::c] on fn t(){}",
                "expect tests crates/flux-x/tests/t.rs [clippy::d] on the file",
                "expect tests crates/flux-x/tests/t.rs [clippy::e] on the module around it",
            ]
        );
    }

    #[test]
    fn an_expect_may_go_or_stay_but_not_come_or_widen() {
        let before = tree(&[(
            LIB,
            "#[expect(clippy::a, reason = \"r\")]\nfn a() {}\nfn b() {\n    #[expect(clippy::c, reason = \"r\")]\n    let x = 1;\n}\n",
        )]);
        assert_eq!(added(&before, &before), [""; 0]);
        let fewer = tree(&[(
            LIB,
            "#[expect(clippy::a, reason = \"another reason\")]\n\nfn a() {}\nfn b() {\n    let x = 1;\n}\n",
        )]);
        assert_eq!(added(&before, &fewer), [""; 0]);
        // One more lint on the same expect.
        let wider = tree(&[(
            LIB,
            "#[expect(clippy::a, clippy::b, reason = \"r\")]\nfn a() {}\nfn b() {\n    #[expect(clippy::c, reason = \"r\")]\n    let x = 1;\n}\n",
        )]);
        assert_eq!(
            added(&before, &wider),
            ["expect shipped crates/flux-x/src/lib.rs [clippy::a, clippy::b] on fn a(){}"]
        );
        // The same lint, moved from a statement to the whole function.
        let moved = tree(&[(
            LIB,
            "#[expect(clippy::a, reason = \"r\")]\nfn a() {}\n#[expect(clippy::c, reason = \"r\")]\nfn b() {\n    let x = 1;\n}\n",
        )]);
        assert_eq!(
            added(&before, &moved),
            ["expect shipped crates/flux-x/src/lib.rs [clippy::c] on fn b(){"]
        );
        // One taken away and one for the whole crate put in: the count is the same.
        let swapped = tree(&[(
            LIB,
            "#![expect(clippy::c, reason = \"r\")]\n#[expect(clippy::a, reason = \"r\")]\nfn a() {}\nfn b() {\n    let x = 1;\n}\n",
        )]);
        assert_eq!(
            added(&before, &swapped),
            ["expect shipped crates/flux-x/src/lib.rs [clippy::c] on the file"]
        );
        // A second like the first is one more.
        let twice = tree(&[(
            LIB,
            "#[expect(clippy::a, reason = \"r\")]\nfn a() {}\nmod m {\n#[expect(clippy::a, reason = \"r\")]\nfn a() {}\n}\nfn b() {\n    #[expect(clippy::c, reason = \"r\")]\n    let x = 1;\n}\n",
        )]);
        assert_eq!(added(&before, &twice).len(), 1);
    }
}
