//! No file grows past a size.
//!
//! A file of shipped code may be [`SHIPPED_GOAL`] lines; a file that
//! is all tests, [`TEST_GOAL`]. The files that were longer when the
//! rule came in are listed in `long-files.txt`, each with its length
//! then. A listed file may not grow, and when it shrinks its number
//! must come down with it, so what is won is kept. No file may be
//! added to the list and no number in it raised: that is for a
//! reviewer to refuse, and the test says so when it fails.
//!
//! To lower the numbers after shortening files:
//!
//! ```sh
//! FLUX_RULES_LOWER=1 cargo test -p flux-rules
//! ```

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::source::{SourceFile, files, root};

/// The most lines of shipped code in one file: its lines above its
/// `#[cfg(test)]` module.
const SHIPPED_GOAL: usize = 500;
/// The most lines in a file that is all tests.
const TEST_GOAL: usize = 1500;

/// The list of files still over their goal, from the top of the
/// repository.
const LIST: &str = "crates/flux-rules/long-files.txt";

/// What a file is held to and how long it is.
struct Held {
    name: String,
    lines: usize,
    goal: usize,
}

impl Held {
    fn of(file: &SourceFile) -> Self {
        let (lines, goal) = if file.only_tests {
            (file.lines.len(), TEST_GOAL)
        } else {
            (file.shipped_lines(), SHIPPED_GOAL)
        };
        Self {
            name: file.name.clone(),
            lines,
            goal,
        }
    }

    /// What is wrong with this file's length, given the number the
    /// list holds for it, if anything is.
    fn fault(&self, listed: Option<usize>) -> Option<String> {
        let Self { name, lines, goal } = self;
        match listed {
            None if lines > goal => Some(format!(
                "{name}: {lines} lines, over {goal}. Split it; do not add it to {LIST}"
            )),
            Some(was) if *lines > was => Some(format!(
                "{name}: grew from {was} to {lines} lines. Split it; do not raise its number"
            )),
            Some(was) if *lines < was => Some(format!(
                "{name}: now {lines} lines, listed as {was}. Lower it (FLUX_RULES_LOWER=1)"
            )),
            _ => None,
        }
    }
}

/// The list as written: file name to the length it is held at.
fn listed(text: &str) -> BTreeMap<String, usize> {
    text.lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .map(|line| {
            let (lines, name) = line.split_once(' ').expect("a line is `<lines> <file>`");
            let lines = lines.parse().expect("a line starts with a number");
            (name.to_string(), lines)
        })
        .collect()
}

/// The list with every number brought down to its file's length now,
/// and the files that have reached their goal (or are gone) left out.
/// Never adds a file and never raises a number.
fn lowered(text: &str, held: &[Held]) -> String {
    let was = listed(text);
    let mut out: Vec<String> = text
        .lines()
        .filter(|line| line.starts_with('#'))
        .map(str::to_string)
        .collect();
    let mut still: Vec<(usize, &str)> = held
        .iter()
        .filter_map(|file| {
            let was = *was.get(&file.name)?;
            (file.lines > file.goal).then(|| (file.lines.min(was), file.name.as_str()))
        })
        .collect();
    still.sort_by(|a, b| b.cmp(a));
    out.extend(still.iter().map(|(lines, name)| format!("{lines} {name}")));
    out.join("\n") + "\n"
}

fn list_path() -> PathBuf {
    root().join(LIST)
}

#[test]
fn no_file_is_longer_than_it_may_be() {
    let held: Vec<Held> = files().iter().map(Held::of).collect();
    let path = list_path();
    let mut text = std::fs::read_to_string(&path).expect("the list of long files is readable");
    if std::env::var_os("FLUX_RULES_LOWER").is_some() {
        text = lowered(&text, &held);
        std::fs::write(&path, &text).expect("the list of long files can be written");
    }
    let listed = listed(&text);
    let mut faults: Vec<String> = held
        .iter()
        .filter_map(|file| file.fault(listed.get(&file.name).copied()))
        .collect();
    let gone = listed
        .keys()
        .filter(|name| !held.iter().any(|file| &file.name == *name));
    faults.extend(gone.map(|name| format!("{name}: listed, but there is no such file")));
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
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

/// Ways a file could hold more than its lines show, or hide lines
/// from the count. None is used; none may be.
#[test]
fn no_file_hides_its_size() {
    const WAYS: [&str; 3] = ["#[rustfmt::skip]", "include!(", "#[path"];
    let hidden: Vec<String> = files()
        .iter()
        .filter(|file| !file.name.starts_with("crates/flux-rules/"))
        .flat_map(|file| {
            file.lines.iter().enumerate().filter_map(|(at, line)| {
                let way = WAYS.iter().find(|way| line.contains(**way))?;
                Some(format!("{}:{}: {way}", file.name, at + 1))
            })
        })
        .collect();
    assert!(
        hidden.is_empty(),
        "not allowed here:\n{}",
        hidden.join("\n")
    );
}

/// All of Flux's Rust is under `crates/`, where these rules look.
#[test]
fn there_is_no_rust_outside_the_crates() {
    let stray: Vec<String> = std::fs::read_dir(root())
        .expect("the top of the repository is readable")
        .filter_map(|entry| {
            let path = entry.expect("a folder entry is readable").path();
            let name = path.file_name()?.to_str()?.to_string();
            let is_rust = path.extension().is_some_and(|ext| ext == "rs");
            let is_source_folder = path.is_dir() && matches!(name.as_str(), "src" | "tests");
            (is_rust || is_source_folder).then_some(name)
        })
        .collect();
    assert!(stray.is_empty(), "Rust outside crates/: {stray:?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(lines: usize) -> Held {
        Held {
            name: "a.rs".to_string(),
            lines,
            goal: 500,
        }
    }

    #[test]
    fn a_file_within_its_goal_needs_no_entry() {
        assert_eq!(held(500).fault(None), None);
    }

    #[test]
    fn a_file_over_its_goal_and_not_listed_is_refused() {
        let fault = held(501).fault(None).unwrap();
        assert!(fault.contains("do not add it"), "{fault}");
    }

    #[test]
    fn a_listed_file_may_not_grow_and_must_be_lowered_when_it_shrinks() {
        assert_eq!(held(800).fault(Some(800)), None);
        let grew = held(801).fault(Some(800)).unwrap();
        assert!(grew.contains("grew from 800 to 801"), "{grew}");
        let shrank = held(640).fault(Some(800)).unwrap();
        assert!(shrank.contains("now 640 lines, listed as 800"), "{shrank}");
    }

    #[test]
    fn lowering_never_adds_a_file_or_raises_a_number() {
        let list = "# why\n800 a.rs\n700 gone.rs\n600 done.rs\n";
        let file = |name: &str, lines| Held {
            name: name.to_string(),
            lines,
            goal: 500,
        };
        let now = [
            file("a.rs", 900),
            file("done.rs", 480),
            file("new.rs", 2000),
        ];
        assert_eq!(lowered(list, &now), "# why\n800 a.rs\n");
        let now = [file("a.rs", 640), file("done.rs", 520)];
        assert_eq!(lowered(list, &now), "# why\n640 a.rs\n520 done.rs\n");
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
}
