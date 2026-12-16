//! What shipped code may not hold, and clippy cannot say.

use crate::source::{SourceFile, Tree};

/// The `assert!` family, release and debug.
const ASSERTS: [&str; 6] = [
    "assert!",
    "assert_eq!",
    "assert_ne!",
    "debug_assert!",
    "debug_assert_eq!",
    "debug_assert_ne!",
];

/// The same macros brought in under another name, which the search
/// for their own names would miss.
const ALIASES: [&str; 6] = [
    "assert as ",
    "assert_eq as ",
    "assert_ne as ",
    "debug_assert as ",
    "debug_assert_eq as ",
    "debug_assert_ne as ",
];

/// The asserts in the file's shipped code, each as a fault. One
/// form is let be: `const _: () = assert!(…);` (or a block of them),
/// which is checked when the crate is built and can stop nothing
/// that runs.
fn asserts(file: &SourceFile) -> Vec<String> {
    let code = &file.squeezed;
    let at_build = code.build_time_checks();
    let mut found: Vec<(usize, &str)> = ASSERTS
        .iter()
        .chain(&ALIASES)
        .flat_map(|name| {
            code.finds(name)
                .into_iter()
                .map(move |at| (at, name.trim_end()))
        })
        .filter(|(at, _)| !file.in_tests(*at))
        .filter(|(at, _)| !at_build.iter().any(|check| check.contains(at)))
        .collect();
    found.sort_unstable();
    found
        .into_iter()
        .map(|(at, name)| format!("{}: {name}", file.place(at)))
        .collect()
}

/// Shipped code does not stop the program on purpose: `panic!` and
/// `unwrap` are lints, and an assert is the same thing by another
/// name. (A `debug_assert!` is a check the released program does not
/// make at all.) What cannot hold is refused with an error or a line
/// in the log. Tests assert freely, and so does this crate, which is
/// all tests.
#[test]
fn nothing_shipped_asserts() {
    let faults: Vec<String> = Tree::here()
        .files
        .iter()
        .filter(|file| !file.name.starts_with("crates/flux-rules/"))
        .flat_map(asserts)
        .collect();
    assert!(
        faults.is_empty(),
        "an assert in shipped code (return an error, or log and refuse):\n{}",
        faults.join("\n")
    );
}

/// The conditions in the file that may not switch code, each as a
/// fault (`attrs::trick` says which and why).
fn hidden_from_lints(file: &SourceFile) -> Vec<String> {
    crate::attrs::predicates(file.squeezed.text())
        .into_iter()
        .filter_map(|(at, predicate)| {
            let why = crate::attrs::trick(predicate)?;
            Some(format!("{}: cfg `{predicate}`: {why}", file.place(at)))
        })
        .collect()
}

/// Code under `cfg(not(clippy))` is code the lints never see; code
/// under a `debug_assertions` condition is in one kind of build
/// only; code under `cfg(any())` is in none. No condition names
/// clippy or `debug_assertions` at all, however it is wrapped, and
/// none is always true or always false. In shipped code and in
/// tests.
#[test]
fn no_code_hides_from_the_lints() {
    let faults: Vec<String> = Tree::here()
        .files
        .iter()
        .flat_map(hidden_from_lints)
        .collect();
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(text: &str) -> SourceFile {
        SourceFile::of("crates/flux-x/src/a.rs", text)
    }

    #[test]
    fn an_assert_in_shipped_code_is_found() {
        let found = asserts(&file(
            "fn a(x: u8) {\n    assert!(x > 0);\n    debug_assert_eq! (x, 1);\n}\n",
        ));
        assert_eq!(
            found,
            [
                "crates/flux-x/src/a.rs:2: assert!",
                "crates/flux-x/src/a.rs:3: debug_assert_eq!"
            ]
        );
        for name in ASSERTS {
            assert_eq!(
                asserts(&file(&format!("fn a() {{ {name}(true); }}\n"))).len(),
                1,
                "{name}"
            );
        }
    }

    #[test]
    fn an_assert_in_a_test_is_let_be() {
        let none = |text: &str| assert_eq!(asserts(&file(text)), [""; 0], "{text}");
        none("#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() { assert!(true); }\n}\n");
        none("#[cfg(test)]\nfn helper() { assert_eq!(1, 1); }\n");
        none("#[cfg(test)]\nimpl A {\n    fn check(&self) { assert!(self.ok); }\n}\n");
        none("// assert!(x)\nfn a() { log(\"assert!(x)\"); }\n");
        none("const _: () = assert!(usize::BITS <= u64::BITS);\n");
        let tests = SourceFile::of("crates/flux-x/tests/a.rs", "fn t() { assert!(true); }\n");
        assert_eq!(asserts(&tests), [""; 0]);
    }

    #[test]
    fn a_mark_on_something_else_does_not_cover_an_assert() {
        // Below the test module, and under a mark that is on a
        // statement, not an item.
        let below = "#[cfg(test)]\nmod tests {}\nfn a() { assert!(true); }\n";
        assert_eq!(asserts(&file(below)).len(), 1);
        let statement = "fn a() {\n    #[cfg(test)]\n    b();\n    assert!(true);\n}\n";
        assert_eq!(asserts(&file(statement)).len(), 1);
        let named_const = "const A: () = assert!(true);\n";
        assert_eq!(asserts(&file(named_const)).len(), 1);
    }

    #[test]
    fn an_assert_under_another_name_is_found() {
        let found = |text: &str| asserts(&file(text));
        assert_eq!(
            found("use std::assert as check;\n"),
            ["crates/flux-x/src/a.rs:1: assert as"]
        );
        assert_eq!(
            found("use core::{debug_assert_eq as same, mem};\n").len(),
            1
        );
        assert_eq!(
            found("use std::{\n    assert_ne\n        as differ,\n};\n").len(),
            1
        );
        assert_eq!(found("#[cfg(test)]\nuse std::assert as check;\n"), [""; 0]);
    }

    #[test]
    fn a_build_time_check_may_be_a_block() {
        let found = |text: &str| asserts(&file(text)).len();
        assert_eq!(
            found("const _: () = {\n    assert!(A <= B);\n    assert!(B <= C);\n};\n"),
            0
        );
        assert_eq!(
            found("const _: () = { assert!(A); };\nfn a() { assert!(true); }\n"),
            1
        );
        assert_eq!(
            found("const _: () = assert!(A);\nfn a() { assert!(true); }\n"),
            1
        );
    }

    #[test]
    fn code_switched_by_clippy_or_a_debug_build_is_found() {
        let found = |text: &str| hidden_from_lints(&file(text)).len();
        assert_eq!(found("#[cfg(not(clippy))]\nfn a() {}\n"), 1);
        assert_eq!(found("#[cfg( not( clippy ) )]\nfn a() {}\n"), 1);
        assert_eq!(found("#[cfg(clippy)]\nfn a() {}\n"), 1);
        assert_eq!(found("#[cfg_attr(clippy, allow(unused))]\nfn a() {}\n"), 1);
        assert_eq!(found("fn a() { if cfg!(all(unix, not(clippy))) {} }\n"), 1);
        assert_eq!(found("#[cfg(not(debug_assertions))]\nfn a() {}\n"), 1);
        assert_eq!(found("#[cfg(not(all(debug_assertions)))]\nfn a() {}\n"), 1);
        assert_eq!(found("#[cfg(debug_assertions)]\nfn a() {}\n"), 1);
        assert_eq!(found("fn a() { if cfg!(not(debug_assertions)) {} }\n"), 1);
    }

    #[test]
    fn code_in_no_build_or_every_build_is_found() {
        let found = |text: &str| hidden_from_lints(&file(text));
        assert_eq!(
            found("fn a() {}\n#[cfg(any())]\nfn b() {}\n"),
            [
                "crates/flux-x/src/a.rs:2: cfg `any()`: `any()` is never true: code under it is in no build"
            ]
        );
        assert_eq!(found("#[cfg(not(any()))]\nfn b() {}\n").len(), 1);
        assert_eq!(found("#[cfg(all())]\nfn b() {}\n").len(), 1);
        assert_eq!(found("#[cfg(false)]\nfn b() {}\n").len(), 1);
        assert_eq!(found("#[cfg(true)]\nfn b() {}\n").len(), 1);
        assert_eq!(found("#[cfg_attr(any(), ignore)]\nfn b() {}\n").len(), 1);
        assert_eq!(found("#![cfg(any())]\n").len(), 1);
    }

    #[test]
    fn an_honest_condition_is_let_be() {
        let found = |text: &str| hidden_from_lints(&file(text)).len();
        assert_eq!(
            found("#[expect(clippy::unwrap_used, reason = \"x\")]\nfn a() {}\n"),
            0
        );
        assert_eq!(
            found("// cfg(not(clippy))\nfn a() { b(\"cfg(clippy)\") }\n"),
            0
        );
        assert_eq!(
            found("#[cfg(any(target_os = \"macos\", test))]\nfn a() {}\n"),
            0
        );
        assert_eq!(
            found("#[cfg(all(test, unix))]\nfn a(clippy: bool) { any(); }\n"),
            0
        );
    }
}
