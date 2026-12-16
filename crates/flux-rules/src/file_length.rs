//! No file grows past a size.
//!
//! The limits only go down. Each is pinned at the longest file there
//! is today, and the test fails when that file gets shorter and the
//! number is not lowered to match, until the number reaches its goal.

use crate::source::{SourceFile, files};

/// The most lines of shipped code in one file: its lines above its
/// `#[cfg(test)]` module.
const SHIPPED_LINES: usize = 1260;
/// Where [`SHIPPED_LINES`] is going.
const SHIPPED_LINES_GOAL: usize = 500;

/// The most lines in a file that is all tests.
const TEST_LINES: usize = 7269;
/// Where [`TEST_LINES`] is going.
const TEST_LINES_GOAL: usize = 1500;

#[test]
fn no_file_of_shipped_code_is_too_long() {
    let sizes = sizes(|file| (!file.only_tests).then(|| file.shipped_lines()));
    hold("SHIPPED_LINES", SHIPPED_LINES, SHIPPED_LINES_GOAL, &sizes);
}

#[test]
fn no_file_of_tests_is_too_long() {
    let sizes = sizes(|file| file.only_tests.then_some(file.lines.len()));
    hold("TEST_LINES", TEST_LINES, TEST_LINES_GOAL, &sizes);
}

/// A file's tests come last, so "the lines above the test module" is
/// all of its shipped code.
#[test]
fn nothing_ships_from_below_a_files_tests() {
    let below: Vec<String> = files()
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
    while let Some(line) = file.lines.get(at) {
        if in_tests {
            // rustfmt puts a module's closing brace at the margin.
            in_tests = line != "}";
        } else if line == "#[cfg(test)]" {
            let opens = file.lines.get(at + 1)?;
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

#[test]
fn code_below_the_tests_is_found() {
    let file = |text: &str| SourceFile {
        name: String::new(),
        lines: text.lines().map(str::to_string).collect(),
        only_tests: false,
    };
    let tests = "#[cfg(test)]\nmod tests {\n    fn t() {}\n}\n";
    assert_eq!(first_line_below_the_tests(&file("fn a() {}\n")), None);
    assert_eq!(first_line_below_the_tests(&file(tests)), None);
    let two = format!("{tests}\n#[cfg(test)]\nmod more {{\n}}\n");
    assert_eq!(first_line_below_the_tests(&file(&two)), None);
    let shipped = format!("{tests}\nfn late() {{}}\n");
    assert_eq!(first_line_below_the_tests(&file(&shipped)), Some(5));
    let helper = format!("{tests}#[cfg(test)]\nfn helper() {{}}\n");
    assert_eq!(first_line_below_the_tests(&file(&helper)), Some(4));
}

/// Each file `measure` gives a size for, largest first.
fn sizes(measure: impl Fn(&SourceFile) -> Option<usize>) -> Vec<(usize, String)> {
    let mut sizes: Vec<(usize, String)> = files()
        .iter()
        .filter_map(|file| Some((measure(file)?, file.name.clone())))
        .collect();
    sizes.sort_by(|a, b| b.cmp(a));
    sizes
}

/// Fails if a file is over `limit`, or if none is near it any more
/// and `limit` could come down toward `goal`.
fn hold(name: &str, limit: usize, goal: usize, sizes: &[(usize, String)]) {
    assert!(limit >= goal, "{name} is below its goal of {goal}");
    let over: Vec<String> = sizes
        .iter()
        .filter(|(lines, _)| *lines > limit)
        .map(|(lines, file)| format!("{file}: {lines}"))
        .collect();
    assert!(
        over.is_empty(),
        "longer than {limit} lines (split the file; do not raise {name}):\n{}",
        over.join("\n")
    );
    let longest = sizes.first().map_or(0, |(lines, _)| *lines);
    let could_be = longest.max(goal);
    assert!(
        limit == could_be,
        "the longest file is now {longest} lines: lower {name} from {limit} to {could_be}"
    );
}

#[test]
#[should_panic(expected = "do not raise")]
fn a_file_over_the_limit_fails() {
    hold("LIMIT", 800, 500, &[(801, "a.rs".to_string())]);
}

#[test]
#[should_panic(expected = "lower LIMIT from 800 to 640")]
fn a_limit_left_above_the_longest_file_fails() {
    hold("LIMIT", 800, 500, &[(640, "a.rs".to_string())]);
}

#[test]
fn at_its_goal_a_limit_stays_there() {
    hold("LIMIT", 500, 500, &[(120, "a.rs".to_string())]);
    hold("LIMIT", 800, 500, &[(800, "a.rs".to_string())]);
}
