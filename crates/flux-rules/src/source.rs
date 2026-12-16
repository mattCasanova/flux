//! The source files of the workspace, as the rules read them.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// One `.rs` file of the workspace.
pub(crate) struct SourceFile {
    /// Its path from the top of the repository, for messages.
    pub(crate) name: String,
    pub(crate) lines: Vec<String>,
    /// Whether the whole file is tests: in a crate's own `tests` or
    /// `examples` folder, or a module its parent declares under
    /// `#[cfg(test)]`.
    pub(crate) only_tests: bool,
}

impl SourceFile {
    /// The line (counted from 0) where the file's own `#[cfg(test)]`
    /// module opens, if it has one written in the file.
    pub(crate) fn tests_start(&self) -> Option<usize> {
        self.lines.windows(2).position(|pair| {
            let [mark, opens] = pair else { return false };
            mark == "#[cfg(test)]" && opens.starts_with("mod ") && opens.ends_with('{')
        })
    }

    /// How many of the file's lines ship: all of them, or those above
    /// its test module.
    pub(crate) fn shipped_lines(&self) -> usize {
        self.tests_start().unwrap_or(self.lines.len())
    }
}

/// The top of the repository.
pub(crate) fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("this crate is two folders below the top")
        .to_path_buf()
}

/// Every `.rs` file under `crates/`, in path order.
pub(crate) fn files() -> Vec<SourceFile> {
    let root = root();
    let mut paths = Vec::new();
    rust_files_under(&root.join("crates"), &mut paths);
    paths.sort();
    assert!(paths.len() > 100, "found only {} files", paths.len());

    let read: Vec<(PathBuf, Vec<String>)> = paths
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(&path).expect("a source file is readable text");
            let lines = text.lines().map(str::to_string).collect();
            (path, lines)
        })
        .collect();
    let test_modules: BTreeSet<PathBuf> = read
        .iter()
        .flat_map(|(path, lines)| test_modules_declared(path, lines))
        .collect();

    read.into_iter()
        .map(|(path, lines)| {
            let name = path
                .strip_prefix(&root)
                .expect("found under the root")
                .display()
                .to_string();
            // Cargo's own two folders, straight under the crate:
            // `crates/<crate>/tests` and `crates/<crate>/examples`.
            // A folder of that name anywhere else is shipped code.
            let in_test_folder = matches!(name.split('/').nth(2), Some("tests" | "examples"));
            // `state/tests.rs` is the module itself; `state/tests/x.rs`
            // would be a file of it.
            let in_test_module = test_modules
                .iter()
                .any(|module| path.with_extension("").starts_with(module));
            SourceFile {
                name,
                lines,
                only_tests: in_test_folder || in_test_module,
            }
        })
        .collect()
}

fn rust_files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("a source folder is readable") {
        let path = entry.expect("a folder entry is readable").path();
        if path.is_dir() {
            rust_files_under(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// The modules `lines` (the file at `path`) declares under
/// `#[cfg(test)]` and keeps in files of their own, each as the path
/// of its file without the `.rs`.
fn test_modules_declared(path: &Path, lines: &[String]) -> Vec<PathBuf> {
    let stem = path.file_stem().and_then(|stem| stem.to_str());
    let parent = path.parent().expect("a file is in a folder");
    // `lib.rs`, `main.rs` and `mod.rs` keep their modules beside
    // them; any other file keeps them in the folder of its own name.
    let home = match stem {
        Some("lib" | "main" | "mod") => parent.to_path_buf(),
        Some(stem) => parent.join(stem),
        None => return Vec::new(),
    };
    lines
        .windows(2)
        .filter_map(|pair| {
            let [mark, declares] = pair else { return None };
            // At the margin only: a module declared inside another
            // is not a file beside this one.
            if mark != "#[cfg(test)]" || declares.starts_with(' ') {
                return None;
            }
            let name = declares.strip_suffix(';')?.rsplit_once("mod ")?.1;
            Some(home.join(name))
        })
        .collect()
}

#[test]
fn the_files_that_are_all_tests_are_known() {
    let all = files();
    let only_tests = |name: &str| {
        all.iter()
            .find(|file| file.name == name)
            .unwrap_or_else(|| panic!("no file {name}"))
            .only_tests
    };
    assert!(only_tests("crates/flux-app/src/app/harness.rs"));
    assert!(only_tests("crates/flux-terminal/src/state/tests.rs"));
    assert!(only_tests("crates/flux-terminal/src/zsh_e2e.rs"));
    assert!(only_tests("crates/flux-renderer/tests/capture.rs"));
    assert!(only_tests("crates/flux-rules/src/source.rs"));
    assert!(!only_tests("crates/flux-app/src/app.rs"));
    assert!(!only_tests("crates/flux-terminal/src/state.rs"));
}

#[test]
fn a_test_module_declared_inside_another_marks_no_file() {
    let lines: Vec<String> = ["mod inner {", "    #[cfg(test)]", "    mod display;", "}"]
        .map(str::to_string)
        .to_vec();
    assert!(test_modules_declared(Path::new("crates/x/src/app.rs"), &lines).is_empty());
    let lines: Vec<String> = ["#[cfg(test)]", "mod harness;"]
        .map(str::to_string)
        .to_vec();
    assert_eq!(
        test_modules_declared(Path::new("crates/x/src/app.rs"), &lines),
        [PathBuf::from("crates/x/src/app/harness")]
    );
}

#[test]
fn shipped_lines_stop_at_the_test_module() {
    let file = |text: &str| SourceFile {
        name: String::new(),
        lines: text.lines().map(str::to_string).collect(),
        only_tests: false,
    };
    assert_eq!(file("fn a() {}\nfn b() {}\n").shipped_lines(), 2);
    let with_tests = file("fn a() {}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n}\n");
    assert_eq!(with_tests.shipped_lines(), 2);
    // A test-only function is not the test module.
    let helper = file("#[cfg(test)]\nfn only_for_tests() {}\nfn b() {}\n");
    assert_eq!(helper.shipped_lines(), 3);
}
