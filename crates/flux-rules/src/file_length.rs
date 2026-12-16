//! No file grows past a size, and none hides its size.
//!
//! A file may be [`MOST_LINES`] lines, its tests included, whether
//! it is shipped code or all tests. There is no list of files let
//! past: a file over the limit is split.

use crate::limits::{MOST_COLUMNS, MOST_LINES};
use crate::source::{SourceFile, Tree};

/// What is wrong with the file's length, if anything is.
fn too_long(file: &SourceFile) -> Option<String> {
    let lines = file.lines.len();
    (lines > MOST_LINES)
        .then(|| format!("{}: {lines} lines, over {MOST_LINES}. Split it", file.name))
}

#[test]
fn no_file_is_longer_than_it_may_be() {
    let faults: Vec<String> = Tree::here().files.iter().filter_map(too_long).collect();
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}

/// The lines of the file that are too long, each as a fault.
fn long_lines(file: &SourceFile) -> Vec<String> {
    let lengths = file.lines.iter().map(|line| line.chars().count());
    lengths
        .enumerate()
        .filter(|(_, length)| *length > MOST_COLUMNS)
        .map(|(at, length)| {
            format!(
                "{}:{}: {length} characters, over {MOST_COLUMNS}",
                file.name,
                at + 1
            )
        })
        .collect()
}

/// A long line is a way round the limit on a file's lines.
#[test]
fn no_line_is_longer_than_it_may_be() {
    let faults: Vec<String> = Tree::here().files.iter().flat_map(long_lines).collect();
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}

/// A file's tests come last: what ships is read first, and nothing
/// that ships is lost below them.
#[test]
fn nothing_ships_from_below_a_files_tests() {
    let below: Vec<String> = Tree::here()
        .files
        .iter()
        .filter_map(|file| {
            let line = first_line_below_the_tests(file)?;
            Some(format!("{}:{}", file.name, line + 1))
        })
        .collect();
    assert!(
        below.is_empty(),
        "shipped code below a test module (move the tests to the end): {below:?}"
    );
}

/// The first line (counted from 0) below the file's first test module
/// that is not in a `#[cfg(test)]` module itself.
fn first_line_below_the_tests(file: &SourceFile) -> Option<usize> {
    let mut at = file.tests_start()?;
    let mut in_tests = true;
    while let Some(line) = file.code.get(at) {
        if in_tests {
            // rustfmt puts a module's closing brace at the margin.
            in_tests = line != "}";
        } else if line == "#[cfg(test)]" {
            let opens = file.code.get(at + 1)?;
            if !(opens.starts_with("mod ") && opens.ends_with('{')) {
                return Some(at);
            }
            in_tests = true;
        } else if !line.trim().is_empty() {
            return Some(at);
        }
        at += 1;
    }
    None
}

/// The ways the file holds more than its lines show, or keeps lines
/// from being counted or formatted: each as a fault.
fn hidden(file: &SourceFile) -> Vec<String> {
    // `include as` is the macro brought in under another name.
    const WAYS: [&str; 4] = ["rustfmt::skip", "rustfmt_skip", "include!", "include as "];
    let code = &file.squeezed;
    let named = WAYS
        .iter()
        .flat_map(|way| code.finds(way).into_iter().map(move |at| (at, *way)));
    // `#[path = "…"]`, alone or inside a `cfg_attr`.
    let moved = code
        .attribute_texts()
        .into_iter()
        .filter(|(_, text)| crate::attrs::sets_path(text))
        .map(|(at, _)| (at, "a `path` attribute"));
    let mut found: Vec<(usize, &str)> = named.chain(moved).collect();
    found.sort_unstable();
    found
        .into_iter()
        .map(|(at, way)| format!("{}: {}", file.place(at), way.trim_end()))
        .collect()
}

/// Ways a file could hold more than its lines show, or hide lines
/// from the count. None is used; none may be. (`include_str!` and
/// `include_bytes!` bring in data, not code, and are let be.)
#[test]
fn no_file_hides_its_size() {
    let faults: Vec<String> = Tree::here().files.iter().flat_map(hidden).collect();
    assert!(
        faults.is_empty(),
        "not allowed here:\n{}",
        faults.join("\n")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(text: &str) -> SourceFile {
        SourceFile::of("crates/flux-x/src/a.rs", text)
    }

    #[test]
    fn a_file_over_the_limit_is_refused() {
        assert_eq!(too_long(&file(&"fn a() {}\n".repeat(MOST_LINES))), None);
        let fault = too_long(&file(&"fn a() {}\n".repeat(MOST_LINES + 1))).unwrap();
        assert!(fault.contains("501 lines, over 500"), "{fault}");
    }

    #[test]
    fn a_line_over_the_limit_is_refused() {
        let fits = format!("fn a() {{}}\n// {}\n", "é".repeat(MOST_COLUMNS - 3));
        assert!(long_lines(&file(&fits)).is_empty());
        let over = format!("fn a() {{}}\n// {}\n", "é".repeat(MOST_COLUMNS - 2));
        assert_eq!(
            long_lines(&file(&over)),
            ["crates/flux-x/src/a.rs:2: 251 characters, over 250"]
        );
    }

    #[test]
    fn code_below_the_tests_is_found() {
        let tests = "#[cfg(test)]\nmod tests {\n    fn t() {}\n}\n";
        assert_eq!(first_line_below_the_tests(&file("fn a() {}\n")), None);
        assert_eq!(first_line_below_the_tests(&file(tests)), None);
        let two = format!("{tests}\n#[cfg(test)]\nmod more {{\n}}\n");
        assert_eq!(first_line_below_the_tests(&file(&two)), None);
        let shipped = format!("{tests}\nfn late() {{}}\n");
        assert_eq!(first_line_below_the_tests(&file(&shipped)), Some(5));
        let helper = format!("{tests}#[cfg(test)]\nfn helper() {{}}\n");
        assert_eq!(first_line_below_the_tests(&file(&helper)), Some(4));
        let comment = format!("{tests}\n// the end\n");
        assert_eq!(first_line_below_the_tests(&file(&comment)), None);
    }

    #[test]
    fn each_way_of_hiding_size_is_found_however_it_is_spaced() {
        let ways = |text: &str| hidden(&file(text)).len();
        assert_eq!(ways("#[rustfmt::skip]\nfn a() {}\n"), 1);
        assert_eq!(ways("#[ rustfmt :: skip ]\nfn a() {}\n"), 1);
        assert_eq!(ways("#[cfg_attr(rustfmt, rustfmt_skip)]\nfn a() {}\n"), 1);
        assert_eq!(ways("#![cfg_attr(any(), rustfmt::skip)]\n"), 1);
        assert_eq!(ways("include!(\"b.rs\");\n"), 1);
        assert_eq!(ways("include ! {\"b.rs\"}\n"), 1);
        assert_eq!(ways("#[path = \"b.rs\"]\nmod b;\n"), 1);
        assert_eq!(ways("#[cfg_attr(unix,\n    path=\"b.rs\")]\nmod b;\n"), 1);
        assert_eq!(ways("use std::include as bring;\nbring!(\"b.rs\");\n"), 1);
        assert_eq!(ways("use core::{include as bring, mem};\n"), 1);
        let fault = hidden(&file("fn a() {}\n#[path = \"b.rs\"]\nmod b;\n"));
        assert_eq!(fault, ["crates/flux-x/src/a.rs:2: a `path` attribute"]);
    }

    #[test]
    fn what_only_looks_like_hiding_is_let_be() {
        let ways = |text: &str| hidden(&file(text)).len();
        assert_eq!(ways("const A: &str = include_str!(\"a.txt\");\n"), 0);
        assert_eq!(ways("const A: &[u8] = include_bytes!(\"a.bin\");\n"), 0);
        assert_eq!(ways("// #[rustfmt::skip] and include!(x)\nfn a() {}\n"), 0);
        assert_eq!(ways("const A: &str = \"#[path = x] include!(y)\";\n"), 0);
        assert_eq!(ways("#[custom(path = \"ok\")]\nfn a() {}\n"), 0);
        assert_eq!(ways("#[cfg_attr(path = \"x\", inline)]\nfn a() {}\n"), 0);
        assert_eq!(
            ways("fn a(path: u8) { let path = path; b(path == 1) }\n"),
            0
        );
    }
}
