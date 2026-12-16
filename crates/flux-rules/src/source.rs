//! The files of the repository, as the rules read them.

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use crate::modules;
use crate::scan::{self, Squeezed};

/// Files by name: the path from the top of the repository, and the
/// text there. Built from the folder or from a commit, so one rule
/// can read both.
pub(crate) type Texts = BTreeMap<String, String>;

/// One `.rs` file.
pub(crate) struct SourceFile {
    /// Its path from the top of the repository, for messages.
    pub(crate) name: String,
    /// Its lines as written.
    pub(crate) lines: Vec<String>,
    /// Its lines with comments and the insides of strings blanked.
    pub(crate) code: Vec<String>,
    /// The same code with its white space out.
    pub(crate) squeezed: Squeezed,
    /// Whether the whole file is tests: in a crate's own `tests` or
    /// `examples` folder, opening with `#![cfg(test)]`, or in a
    /// module declared under a `cfg` that is only true for tests.
    pub(crate) only_tests: bool,
    /// Whether it is a crate's root or some file's `mod` names it.
    pub(crate) declared: bool,
    /// What is wrong with how the file switches its modules.
    pub(crate) mod_faults: Vec<String>,
    test_regions: Vec<Range<usize>>,
}

impl SourceFile {
    /// The file `name` holding `text`, not yet placed among others.
    pub(crate) fn of(name: &str, text: &str) -> Self {
        let code = scan::code(text);
        let squeezed = Squeezed::of(&code);
        Self {
            name: name.to_string(),
            lines: text.lines().map(str::to_string).collect(),
            code: code.lines().map(str::to_string).collect(),
            only_tests: in_test_folder(name) || squeezed.opens_as_all_tests(),
            declared: modules::is_root(name),
            mod_faults: Vec::new(),
            test_regions: squeezed.test_regions(),
            squeezed,
        }
    }

    /// The line (counted from 0) where the file's own `#[cfg(test)]`
    /// module opens, if it has one written in the file.
    pub(crate) fn tests_start(&self) -> Option<usize> {
        self.code.windows(2).position(|pair| {
            let [mark, opens] = pair else { return false };
            mark == "#[cfg(test)]" && opens.starts_with("mod ") && opens.ends_with('{')
        })
    }

    /// Whether the code at `at` (a place in `squeezed`) is only
    /// built for tests.
    pub(crate) fn in_tests(&self, at: usize) -> bool {
        self.only_tests || self.test_regions.iter().any(|region| region.contains(&at))
    }

    /// `name:line` of a place in `squeezed`, for a message.
    pub(crate) fn place(&self, at: usize) -> String {
        format!("{}:{}", self.name, self.squeezed.line(at))
    }
}

/// Cargo's own two folders, straight under the crate:
/// `crates/<crate>/tests` and `crates/<crate>/examples`. A folder of
/// that name anywhere else is shipped code.
fn in_test_folder(name: &str) -> bool {
    matches!(name.split('/').nth(2), Some("tests" | "examples"))
}

/// Every Rust file and manifest of one state of the repository.
pub(crate) struct Tree {
    /// In path order.
    pub(crate) files: Vec<SourceFile>,
    /// Every `Cargo.toml`: its path and its text.
    pub(crate) manifests: Vec<(String, String)>,
    /// The name of every file the rules read, Rust or not.
    pub(crate) names: Vec<String>,
}

impl Tree {
    /// The tree these files make.
    pub(crate) fn of(texts: &Texts) -> Self {
        let mut files: Vec<SourceFile> = texts
            .iter()
            .filter(|(name, _)| is_rust(name))
            .map(|(name, text)| SourceFile::of(name, text))
            .collect();
        let mut declared: Vec<modules::Declared> = Vec::new();
        for file in &mut files {
            let mods = modules::declared_by(&file.name, &file.squeezed);
            declared.extend(mods.declared);
            file.mod_faults = mods.faults;
        }
        for file in &mut files {
            let module = modules::module_path(&file.name);
            file.declared |= declared.iter().any(|by| by.path == module);
            // `state/tests.rs` is the module itself; `state/tests/x.rs`
            // is a file of it.
            file.only_tests |= declared
                .iter()
                .any(|by| by.test && module.starts_with(&by.path));
        }
        let manifests = texts
            .iter()
            .filter(|(name, _)| is_manifest(name))
            .map(|(name, text)| (name.clone(), text.clone()))
            .collect();
        let names = texts.keys().cloned().collect();
        Self {
            files,
            manifests,
            names,
        }
    }

    /// The tree in the folder, as it is now, committed or not.
    pub(crate) fn here() -> &'static Self {
        static HERE: LazyLock<Tree> = LazyLock::new(|| {
            let tree = Tree::of(&texts_here());
            assert!(
                tree.files.len() > 100,
                "found only {} files",
                tree.files.len()
            );
            tree
        });
        &HERE
    }
}

fn is_rust(name: &str) -> bool {
    Path::new(name).extension().is_some_and(|ext| ext == "rs")
}

fn is_manifest(name: &str) -> bool {
    name == "Cargo.toml" || name.ends_with("/Cargo.toml")
}

/// The file's own name, without its folders.
pub(crate) fn file_name(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

/// Whether the file is one that sets how cargo, clippy, rustfmt or
/// the toolchain behave, wherever in the repository it is.
pub(crate) fn is_tool_config(name: &str) -> bool {
    const NAMES: [&str; 7] = [
        "clippy.toml",
        ".clippy.toml",
        "rustfmt.toml",
        ".rustfmt.toml",
        "deny.toml",
        "rust-toolchain.toml",
        "rust-toolchain",
    ];
    NAMES.contains(&file_name(name)) || name.split('/').any(|folder| folder == ".cargo")
}

/// Whether the rules read the file of this name: Rust, manifests,
/// tool settings, the gate's scripts and workflows, and all of this
/// crate.
pub(crate) fn is_read(name: &str) -> bool {
    is_rust(name)
        || is_manifest(name)
        || is_tool_config(name)
        || name.starts_with("scripts/")
        || name.starts_with(".github/workflows/")
        || name.starts_with("crates/flux-rules/")
}

/// The top of the repository.
pub(crate) fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("this crate is two folders below the top")
        .to_path_buf()
}

/// Every file the rules read, from the whole repository as it is in
/// the folder now. Left out: `target` and `.git` at the top (build
/// output and git's own files), and `mutants.out*` anywhere (the
/// mutation tool's output). Git ignores all three.
pub(crate) fn texts_here() -> Texts {
    let root = root();
    let mut paths = Vec::new();
    files_under(&root, true, &mut paths);
    paths
        .into_iter()
        .filter_map(|path| {
            let name = path.strip_prefix(&root).expect("found under the root");
            let name = name.to_str().expect("a path is text").to_string();
            is_read(&name).then(|| {
                let text = std::fs::read(&path).expect("a file the rules read is readable");
                let text = String::from_utf8_lossy(&text).into_owned();
                (name, text)
            })
        })
        .collect()
}

fn files_under(dir: &Path, top: bool, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("a folder is readable") {
        let path = entry.expect("a folder entry is readable").path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        let skipped = name.starts_with("mutants.out") || (top && matches!(name, "target" | ".git"));
        if !path.is_dir() {
            out.push(path);
        } else if !skipped {
            files_under(&path, false, out);
        }
    }
}

#[test]
fn the_files_that_are_all_tests_are_known() {
    let all = Tree::here();
    let only_tests = |name: &str| {
        let file = all.files.iter().find(|file| file.name == name);
        file.unwrap_or_else(|| panic!("no file {name}")).only_tests
    };
    assert!(only_tests("crates/flux-app/src/app/harness.rs"));
    assert!(only_tests("crates/flux-terminal/src/state/tests.rs"));
    assert!(only_tests("crates/flux-terminal/src/zsh_e2e.rs"));
    assert!(only_tests("crates/flux-renderer/tests/capture.rs"));
    assert!(only_tests("crates/flux-renderer/tests/capture/pixels.rs"));
    assert!(only_tests("crates/flux-renderer/tests/scenes/card.rs"));
    assert!(only_tests("crates/flux-rules/src/source.rs"));
    assert!(!only_tests("crates/flux-app/src/app.rs"));
    assert!(!only_tests("crates/flux-terminal/src/state.rs"));
    assert!(!only_tests("crates/flux-app/build.rs"));
}

#[test]
fn a_file_is_placed_by_the_files_around_it() {
    let texts: Texts = [
        ("crates/flux-x/src/lib.rs", "mod a;\n#[cfg(test)]\nmod t;\n"),
        ("crates/flux-x/src/a.rs", "fn a() {}\n"),
        ("crates/flux-x/src/t.rs", "mod deeper;\n"),
        ("crates/flux-x/src/t/deeper.rs", "fn d() {}\n"),
        ("crates/flux-x/src/lost.rs", "fn l() {}\n"),
        ("crates/flux-x/Cargo.toml", "[package]\n"),
    ]
    .into_iter()
    .map(|(name, text)| (name.to_string(), text.to_string()))
    .collect();
    let tree = Tree::of(&texts);
    let facts: Vec<(&str, bool, bool)> = tree
        .files
        .iter()
        .map(|file| (file.name.as_str(), file.declared, file.only_tests))
        .collect();
    assert_eq!(
        facts,
        [
            ("crates/flux-x/src/a.rs", true, false),
            ("crates/flux-x/src/lib.rs", true, false),
            ("crates/flux-x/src/lost.rs", false, false),
            ("crates/flux-x/src/t.rs", true, true),
            ("crates/flux-x/src/t/deeper.rs", true, true),
        ]
    );
    assert_eq!(tree.manifests.len(), 1);
}

#[test]
fn code_in_a_test_item_is_known_from_code_that_ships() {
    let file = SourceFile::of(
        "crates/flux-x/src/a.rs",
        "fn a() { one() }\n#[cfg(test)]\nmod tests {\n    fn b() { two() }\n}\n",
    );
    let at = |word: &str| file.squeezed.finds(word)[0];
    assert!(!file.in_tests(at("one")));
    assert!(file.in_tests(at("two")));
    assert_eq!(file.place(at("two")), "crates/flux-x/src/a.rs:4");
    assert_eq!(file.tests_start(), Some(1));
}

#[test]
fn a_file_is_all_tests_by_how_it_opens_not_by_words_inside() {
    let name = "crates/flux-x/src/a.rs";
    assert!(SourceFile::of(name, "#![cfg(test)]\nfn a() {}\n").only_tests);
    assert!(SourceFile::of(name, "#![cfg(all(test, unix))]\nfn a() {}\n").only_tests);
    let inside = SourceFile::of(
        name,
        "mod empty {\n    #![cfg(test)]\n}\nfn a() { one() }\n",
    );
    assert!(!inside.only_tests);
    assert!(!inside.in_tests(inside.squeezed.finds("one")[0]));
    assert!(!SourceFile::of(name, "#![cfg(any(test, unix))]\nfn a() {}\n").only_tests);
}

#[test]
fn the_files_that_steer_the_tools_are_read_wherever_they_are() {
    for read in [
        "clippy.toml",
        "crates/flux-app/.clippy.toml",
        "crates/flux-app/.cargo/config.toml",
        ".cargo/config",
        "rustfmt.toml",
        "deny.toml",
        "rust-toolchain",
        ".github/workflows/new.yml",
        "scripts/gate.sh",
        "crates/flux-rules/loosened.md",
        "crates/flux-rules/src/tripwire/gate.rs",
    ] {
        assert!(is_read(read), "{read}");
    }
    assert!(!is_read("README.md"));
    assert!(!is_read("resources/icon-font/lucide-subset.ttf"));
}
