//! Which file a `mod` line names.
//!
//! Flux lets no `#[path]` move a module (`file_length.rs`), so a
//! module's file is where Rust looks by default, and the `mod` lines
//! alone say which files are part of a crate.

use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::attrs;
use crate::scan::{Squeezed, is_word};

/// A module some file declares and keeps in a file of its own.
pub(crate) struct Declared {
    /// Its file without the `.rs` (or its folder, for a `mod.rs`).
    pub(crate) path: PathBuf,
    /// Whether it is declared under a `cfg` that is only true for
    /// tests, itself or through a module written around it.
    pub(crate) test: bool,
}

/// What a file's `mod` lines say.
pub(crate) struct Mods {
    pub(crate) declared: Vec<Declared>,
    /// Each module switched by a condition that may not switch one,
    /// as a fault.
    pub(crate) faults: Vec<String>,
}

/// Whether cargo builds this file without any `mod` naming it: a
/// library, a program, a build script, a test or an example.
pub(crate) fn is_root(name: &str) -> bool {
    let parts: Vec<&str> = name.split('/').collect();
    matches!(
        parts.as_slice(),
        ["crates", _, "build.rs"]
            | ["crates", _, "src", "lib.rs" | "main.rs"]
            | ["crates", _, "src", "bin", _]
            | ["crates", _, "src", "bin", _, "main.rs"]
            | ["crates", _, "tests" | "examples", _]
            | ["crates", _, "tests" | "examples", _, "main.rs"]
    )
}

/// The file `name` as a `mod` line would name it.
pub(crate) fn module_path(name: &str) -> PathBuf {
    let path = Path::new(name);
    if path.file_name().is_some_and(|file| file == "mod.rs") {
        path.parent().unwrap_or(path).to_path_buf()
    } else {
        path.with_extension("")
    }
}

/// Where the file `name` keeps its modules: beside it for a crate's
/// root and a `mod.rs`, in the folder of its own name for any other.
fn home(name: &str) -> PathBuf {
    let path = Path::new(name);
    if is_root(name) || path.file_name().is_some_and(|file| file == "mod.rs") {
        path.parent().unwrap_or(path).to_path_buf()
    } else {
        path.with_extension("")
    }
}

/// One `mod name;` or `mod name { … }`.
struct ModItem<'a> {
    /// Where `mod` is written.
    at: usize,
    name: &'a str,
    /// What its braces cover, if its body is written there.
    body: Option<Range<usize>>,
    /// The attributes it stands under.
    attributes: Vec<&'a str>,
}

impl ModItem<'_> {
    fn is_test(&self) -> bool {
        self.attributes
            .iter()
            .any(|attribute| attrs::is_test_mark(attribute))
    }
}

/// Where the item whose `mod` is at `at` starts: at its `pub`,
/// `pub(…)`, or at `mod` itself.
fn before_visibility(text: &str, at: usize) -> usize {
    let before = text.get(..at).unwrap_or("");
    if before.ends_with("pub ") {
        return at - "pub ".len();
    }
    let scoped = before.rfind("pub(").filter(|start| {
        let between = before.get(*start..).unwrap_or("");
        between.ends_with(')') && between.matches(')').count() == 1
    });
    scoped.unwrap_or(at)
}

/// The attributes that end where the item at `start` begins, one
/// after another with nothing between.
fn attributes_above<'a>(
    code: &'a Squeezed,
    all: &[Range<usize>],
    mut start: usize,
) -> Vec<&'a str> {
    let mut above = Vec::new();
    while let Some(attribute) = all
        .iter()
        .find(|attribute| attribute.end == start && attribute.start < start)
    {
        above.push(code.slice(attribute.clone()));
        start = attribute.start;
    }
    above
}

fn mod_items(code: &Squeezed) -> Vec<ModItem<'_>> {
    let text = code.text();
    let all = code.attributes();
    let opener = "mod ";
    code.finds(opener)
        .into_iter()
        .filter_map(|at| {
            let rest = text.get(at + opener.len()..)?;
            let end = rest.find(|c| !is_word(c))?;
            let (name, after) = rest.split_at(end);
            let open = at + opener.len() + end;
            let body = match after.bytes().next()? {
                b';' => None,
                b'{' => Some(open..code.closing(open)?),
                _ => return None,
            };
            let attributes = attributes_above(code, &all, before_visibility(text, at));
            (!name.is_empty()).then_some(ModItem {
                at,
                name,
                body,
                attributes,
            })
        })
        .collect()
}

/// The bodies of the file's `macro_rules!`: a `mod` line in one is
/// a pattern, not a module.
fn macro_bodies(code: &Squeezed) -> Vec<Range<usize>> {
    code.finds("macro_rules!")
        .into_iter()
        .filter_map(|at| {
            let open = at + code.slice(at..code.text().len()).find(['{', '('])?;
            Some(open..code.closing(open)?)
        })
        .collect()
}

/// What is wrong with the conditions a module stands under.
fn switch_fault(file: &str, code: &Squeezed, item: &ModItem<'_>) -> Option<String> {
    let bad = item.attributes.iter().find(|attribute| {
        attrs::cfg_of(attribute).is_some_and(|predicate| !attrs::switches_a_module(predicate))
    })?;
    Some(format!(
        "{file}:{}: `mod {}` under {bad}: a module is switched only by `test` or by the target, \
         so that every file is in a build the gate makes",
        code.line(item.at),
        item.name
    ))
}

/// The modules the file `name` declares in files of their own, and
/// what is wrong with how it switches its modules.
pub(crate) fn declared_by(name: &str, code: &Squeezed) -> Mods {
    let home = home(name);
    let dead = macro_bodies(code);
    let items: Vec<ModItem<'_>> = mod_items(code)
        .into_iter()
        .filter(|item| !dead.iter().any(|body| body.contains(&item.at)))
        .collect();
    let declared = items
        .iter()
        .filter(|item| item.body.is_none())
        .map(|item| {
            let around = || {
                let holds = |outer: &&ModItem<'_>| {
                    outer
                        .body
                        .as_ref()
                        .is_some_and(|body| body.contains(&item.at))
                };
                items.iter().filter(holds)
            };
            let mut path = home.clone();
            path.extend(around().map(|outer| outer.name));
            path.push(item.name);
            let test = item.is_test() || around().any(ModItem::is_test);
            Declared { path, test }
        })
        .collect();
    let faults = items
        .iter()
        .filter_map(|item| switch_fault(name, code, item))
        .collect();
    Mods { declared, faults }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mods(name: &str, text: &str) -> Mods {
        declared_by(name, &Squeezed::of(&crate::scan::code(text)))
    }

    fn declared(name: &str, text: &str) -> Vec<(String, bool)> {
        let found = mods(name, text).declared.into_iter();
        found
            .map(|module| (module.path.display().to_string(), module.test))
            .collect()
    }

    fn shipped(paths: &[&str]) -> Vec<(String, bool)> {
        paths
            .iter()
            .map(|path| ((*path).to_string(), false))
            .collect()
    }

    #[test]
    fn a_module_is_looked_for_where_rust_looks() {
        let text = "mod a;\npub(crate) mod b;\npub mod c;\npub(in crate::x) mod d;\n";
        assert_eq!(
            declared("crates/x/src/lib.rs", text),
            shipped(&[
                "crates/x/src/a",
                "crates/x/src/b",
                "crates/x/src/c",
                "crates/x/src/d"
            ])
        );
        assert_eq!(
            declared("crates/x/src/app.rs", "pub mod a;\n"),
            shipped(&["crates/x/src/app/a"])
        );
        assert_eq!(
            declared("crates/x/src/app/mod.rs", "mod a;\n"),
            shipped(&["crates/x/src/app/a"])
        );
        assert_eq!(
            declared("crates/x/tests/all.rs", "mod a;\n"),
            shipped(&["crates/x/tests/a"])
        );
    }

    #[test]
    fn a_module_written_around_a_declaration_is_part_of_its_path() {
        let text = "mod all {\n    mod a;\n    fn f() {\n    }\n    mod b;\n}\nmod c;\n";
        assert_eq!(
            declared("crates/x/tests/all.rs", text),
            shipped(&[
                "crates/x/tests/all/a",
                "crates/x/tests/all/b",
                "crates/x/tests/c"
            ])
        );
    }

    #[test]
    fn a_test_module_is_known_by_the_mark_above_it() {
        let text = "#[cfg(test)]\n#[other(\n    x\n)]\n\nmod a;\nmod b;\n#[cfg(all(test, unix))]\npub(crate) mod t {\n    mod c;\n}\n#[cfg(any(test, unix))]\nmod d;\n";
        assert_eq!(
            declared("crates/x/src/lib.rs", text),
            [
                ("crates/x/src/a".to_string(), true),
                ("crates/x/src/b".to_string(), false),
                ("crates/x/src/t/c".to_string(), true),
                ("crates/x/src/d".to_string(), false)
            ]
        );
    }

    #[test]
    fn only_a_mod_item_declares() {
        let none = |text: &str| assert!(declared("crates/x/src/lib.rs", text).is_empty(), "{text}");
        none("fn a() { let model = 1; modest(); }\n");
        none("// mod a;\nconst A: &str = \"mod b;\";\n");
        none("mod a::b;\n");
        // A `mod` line in a macro's body is a pattern to be filled
        // in, and names no file.
        none("macro_rules! many {\n    ($name:ident) => {\n        mod hidden;\n    };\n}\n");
        assert_eq!(
            declared(
                "crates/x/src/lib.rs",
                "macro_rules! m {\n    () => { mod hidden; };\n}\nmod real;\n"
            ),
            shipped(&["crates/x/src/real"])
        );
    }

    #[test]
    fn a_module_switched_by_anything_but_test_or_target_is_refused() {
        let faults = |text: &str| mods("crates/x/src/lib.rs", text).faults;
        assert!(faults("#[cfg(test)]\nmod a;\n#[cfg(unix)]\nmod b;\n#[cfg(target_os = \"macos\")]\nmod c {\n}\n").is_empty());
        let feature = faults("mod a;\n#[cfg(feature = \"extra\")]\nmod b;\n");
        assert_eq!(feature.len(), 1);
        assert!(
            feature[0].starts_with("crates/x/src/lib.rs:3: `mod b` under #[cfg(feature=\"\")]"),
            "{feature:?}"
        );
        assert_eq!(
            faults("#[cfg(flux_extra)]\nmod b {\n    mod c;\n}\n").len(),
            1
        );
    }

    #[test]
    fn the_files_cargo_builds_by_itself_are_roots() {
        for root in [
            "crates/x/src/lib.rs",
            "crates/x/src/main.rs",
            "crates/x/build.rs",
            "crates/x/tests/a.rs",
            "crates/x/examples/a.rs",
            "crates/x/src/bin/tool.rs",
            "crates/x/src/bin/tool/main.rs",
            "crates/x/examples/demo/main.rs",
            "crates/x/tests/all/main.rs",
        ] {
            assert!(is_root(root), "{root}");
        }
        assert!(!is_root("crates/x/tests/a/b.rs"));
        assert!(!is_root("crates/x/src/a/lib.rs"));
        assert!(!is_root("crates/x/src/a/main.rs"));
        assert_eq!(
            module_path("crates/x/src/a/mod.rs"),
            Path::new("crates/x/src/a")
        );
        assert_eq!(
            module_path("crates/x/src/a.rs"),
            Path::new("crates/x/src/a")
        );
    }
}
